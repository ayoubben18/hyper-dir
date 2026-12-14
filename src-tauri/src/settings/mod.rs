//! The user's app-wide Settings: one JSON file, one in-memory copy, shared by every Window.

use serde::{Deserialize, Serialize};
use specta::Type;
use tauri::{AppHandle, Manager, State, Theme};
use tauri_specta::Event;

use crate::error::CoreResult;
use crate::store::{Persisted, Store};
use crate::themes::{BUILTIN_DARK, BUILTIN_LIGHT};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase", default)]
pub struct Settings {
    pub appearance: Appearance,
    pub density: Density,
    pub text_size: TextSize,
    /// Theme ids; one that names no Theme of its kind shows the built-in.
    pub light_theme: String,
    pub dark_theme: String,
    /// The app "Open in terminal" opens a Worktree with; empty means Terminal.
    pub terminal_app: String,
    /// How a Diff shows, unless its Split overrides it; a change clears every override.
    pub diff_style: DiffStyle,
    /// The Search hotkey, in the global-shortcut syntax (`Ctrl+Alt+Space`); `None` is off.
    pub search_hotkey: Option<String>,
    /// Launch at login: macOS starts hyper-dir, with no Window, when the user logs in.
    pub launch_at_login: bool,
    /// Page zoom in percent, alike in every Window: View › Zoom In / Out (⌘+ / ⌘−), Actual Size (⌘0).
    pub zoom: u16,
    /// Increments on every save; the UI drops any payload older than the one it holds.
    pub revision: u32,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            appearance: Appearance::System,
            density: Density::Normal,
            text_size: TextSize::Medium,
            light_theme: BUILTIN_LIGHT.into(),
            dark_theme: BUILTIN_DARK.into(),
            terminal_app: String::new(),
            diff_style: DiffStyle::Unified,
            search_hotkey: Some("Ctrl+Alt+Space".into()),
            launch_at_login: false,
            zoom: ZOOM_ACTUAL,
            revision: 0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum Appearance {
    Light,
    Dark,
    System,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum Density {
    Compact,
    Normal,
    Roomy,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum TextSize {
    Small,
    Medium,
    Large,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum DiffStyle {
    /// Removed lines above added ones, in one column.
    Unified,
    /// The old version left, the new right.
    SideBySide,
}

/// The fields to change; an absent field keeps its current value, and `searchHotkey: null`
/// turns the hotkey off.
#[derive(Debug, Clone, Default, Deserialize, Type)]
#[serde(rename_all = "camelCase", default)]
pub struct SettingsChanges {
    #[specta(optional)]
    pub appearance: Option<Appearance>,
    #[specta(optional)]
    pub density: Option<Density>,
    #[specta(optional)]
    pub text_size: Option<TextSize>,
    #[specta(optional)]
    pub light_theme: Option<String>,
    #[specta(optional)]
    pub dark_theme: Option<String>,
    #[specta(optional)]
    pub terminal_app: Option<String>,
    #[specta(optional)]
    pub diff_style: Option<DiffStyle>,
    #[serde(deserialize_with = "present")]
    #[specta(optional, type = Option<String>)]
    pub search_hotkey: Option<Option<String>>,
    #[specta(optional)]
    pub launch_at_login: Option<bool>,
    /// Clamped to `ZOOM_MIN`…`ZOOM_MAX`.
    #[specta(optional)]
    pub zoom: Option<u16>,
}

pub const ZOOM_ACTUAL: u16 = 100;
pub const ZOOM_MIN: u16 = 50;
pub const ZOOM_MAX: u16 = 200;
/// What one Zoom In or Zoom Out adds or takes away.
pub const ZOOM_STEP: u16 = 10;

/// A field that is present, `null` included, is `Some`; an absent one falls to the default.
pub fn present<'de, D, T>(deserializer: D) -> Result<Option<T>, D::Error>
where
    D: serde::Deserializer<'de>,
    T: Deserialize<'de>,
{
    T::deserialize(deserializer).map(Some)
}

impl Settings {
    fn apply(&mut self, changes: SettingsChanges) {
        if let Some(appearance) = changes.appearance {
            self.appearance = appearance;
        }
        if let Some(density) = changes.density {
            self.density = density;
        }
        if let Some(text_size) = changes.text_size {
            self.text_size = text_size;
        }
        if let Some(light_theme) = changes.light_theme {
            self.light_theme = light_theme;
        }
        if let Some(dark_theme) = changes.dark_theme {
            self.dark_theme = dark_theme;
        }
        if let Some(terminal_app) = changes.terminal_app {
            self.terminal_app = terminal_app;
        }
        if let Some(diff_style) = changes.diff_style {
            self.diff_style = diff_style;
        }
        if let Some(search_hotkey) = changes.search_hotkey {
            self.search_hotkey = search_hotkey;
        }
        if let Some(launch_at_login) = changes.launch_at_login {
            self.launch_at_login = launch_at_login;
        }
        if let Some(zoom) = changes.zoom {
            self.zoom = zoom.clamp(ZOOM_MIN, ZOOM_MAX);
        }
    }
}

impl Persisted for Settings {
    fn revision_mut(&mut self) -> &mut u32 {
        &mut self.revision
    }
}

/// Emitted to every Window after a change is saved.
#[derive(Debug, Clone, Serialize, Deserialize, Type, Event)]
pub struct SettingsChanged(pub Settings);

pub struct SettingsState(Store<Settings>);

impl SettingsState {
    pub fn current(&self) -> Settings {
        self.0.current()
    }
}

/// The page zoom a Window's webview takes: 1.0 is actual size.
pub fn zoom_factor(settings: &Settings) -> f64 {
    f64::from(settings.zoom) / 100.0
}

pub fn setup(app: &AppHandle) -> tauri::Result<()> {
    let store = Store::open(app.path().app_config_dir()?.join("settings.json"));
    app.set_theme(native_theme(&store.current()));
    app.manage(SettingsState(store));
    Ok(())
}

#[tauri::command]
pub fn settings_get(state: State<'_, SettingsState>) -> CoreResult<Settings> {
    Ok(state.current())
}

#[tauri::command]
pub fn settings_update(app: AppHandle, changes: SettingsChanges) -> CoreResult<Settings> {
    update(&app, changes)
}

/// Saves the changes, applies what the core itself shows (appearance, zoom) and tells every
/// Window; the menu bar's zoom items change Settings through this too.
pub fn update(app: &AppHandle, changes: SettingsChanges) -> CoreResult<Settings> {
    let state = app.state::<SettingsState>();
    let next = state.0.update(|settings| {
        settings.apply(changes);
        Ok(())
    })?;

    app.set_theme(native_theme(&next));
    for window in app.webview_windows().values() {
        let _ = window.set_zoom(zoom_factor(&next));
    }
    // The change is saved; a Window that misses the event still reads it on its next get.
    let _ = SettingsChanged(next.clone()).emit(app);
    Ok(next)
}

fn native_theme(settings: &Settings) -> Option<Theme> {
    match settings.appearance {
        Appearance::Light => Some(Theme::Light),
        Appearance::Dark => Some(Theme::Dark),
        Appearance::System => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn changes_set_only_the_named_fields() {
        let mut settings = Settings {
            revision: 3,
            ..Settings::default()
        };

        settings.apply(SettingsChanges {
            density: Some(Density::Roomy),
            dark_theme: Some("mine".into()),
            ..SettingsChanges::default()
        });

        let expected = Settings {
            density: Density::Roomy,
            dark_theme: "mine".into(),
            revision: 3,
            ..Settings::default()
        };
        assert_eq!(settings, expected);
    }

    #[test]
    fn zoom_stays_within_its_range() {
        let mut settings = Settings::default();
        assert_eq!(settings.zoom, ZOOM_ACTUAL);
        for (asked, kept) in [(130, 130), (10, ZOOM_MIN), (900, ZOOM_MAX)] {
            settings.apply(SettingsChanges {
                zoom: Some(asked),
                ..SettingsChanges::default()
            });
            assert_eq!(settings.zoom, kept);
        }
    }

    #[test]
    fn settings_saved_before_the_terminal_app_existed_still_load() {
        let saved = serde_json::json!({
            "appearance": "dark",
            "density": "roomy",
            "textSize": "medium",
            "lightTheme": "paper",
            "darkTheme": "mine",
            "revision": 7,
        });

        let settings: Settings = serde_json::from_value(saved).unwrap();
        assert_eq!(settings.terminal_app, "");
        assert_eq!(settings.diff_style, DiffStyle::Unified);
        assert_eq!(settings.search_hotkey.as_deref(), Some("Ctrl+Alt+Space"));
        assert!(!settings.launch_at_login);
        assert_eq!(settings.zoom, ZOOM_ACTUAL);
        assert_eq!(
            (settings.dark_theme.as_str(), settings.revision),
            ("mine", 7)
        );
    }

    #[test]
    fn an_absent_search_hotkey_keeps_it_null_turns_it_off_and_a_combination_sets_it() {
        let changed = |changes: serde_json::Value| {
            let mut settings = Settings::default();
            settings.apply(serde_json::from_value(changes).unwrap());
            settings.search_hotkey
        };

        assert_eq!(
            changed(serde_json::json!({ "launchAtLogin": true })).as_deref(),
            Some("Ctrl+Alt+Space")
        );
        assert_eq!(changed(serde_json::json!({ "searchHotkey": null })), None);
        assert_eq!(
            changed(serde_json::json!({ "searchHotkey": "Super+Shift+K" })).as_deref(),
            Some("Super+Shift+K")
        );
    }
}
