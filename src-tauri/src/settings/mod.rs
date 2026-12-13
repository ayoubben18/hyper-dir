//! The user's app-wide Settings: one JSON file, one in-memory copy, shared by every Window.

mod store;

use serde::{Deserialize, Serialize};
use specta::Type;
use std::sync::Mutex;
use tauri::{AppHandle, Manager, State, Theme};
use tauri_specta::Event;

use crate::error::CoreResult;
use store::Store;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase", default)]
pub struct Settings {
    pub appearance: Appearance,
    pub density: Density,
    pub text_size: TextSize,
    /// Theme ids; one that names no Theme of its kind shows the built-in.
    pub light_theme: String,
    pub dark_theme: String,
    /// Increments on every save; the UI drops any payload older than the one it holds.
    pub revision: u32,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            appearance: Appearance::System,
            density: Density::Normal,
            text_size: TextSize::Medium,
            light_theme: "builtin/light".into(),
            dark_theme: "builtin/dark".into(),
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

/// The fields to change; an absent field keeps its current value.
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
}

impl Settings {
    fn with(&self, changes: SettingsChanges) -> Self {
        Self {
            appearance: changes.appearance.unwrap_or(self.appearance),
            density: changes.density.unwrap_or(self.density),
            text_size: changes.text_size.unwrap_or(self.text_size),
            light_theme: changes
                .light_theme
                .unwrap_or_else(|| self.light_theme.clone()),
            dark_theme: changes
                .dark_theme
                .unwrap_or_else(|| self.dark_theme.clone()),
            revision: self.revision + 1,
        }
    }
}

/// Emitted to every Window after a change is saved.
#[derive(Debug, Clone, Serialize, Deserialize, Type, Event)]
pub struct SettingsChanged(pub Settings);

pub struct SettingsState {
    store: Store,
    /// Held across the save so concurrent updates apply one after another.
    current: Mutex<Settings>,
}

impl SettingsState {
    pub fn current(&self) -> Settings {
        self.current.lock().unwrap().clone()
    }
}

pub fn setup(app: &AppHandle) -> tauri::Result<()> {
    let store = Store::new(app.path().app_config_dir()?.join("settings.json"));
    let current = store.load();
    apply_native_appearance(app, &current);
    app.manage(SettingsState {
        store,
        current: Mutex::new(current),
    });
    Ok(())
}

#[tauri::command]
pub fn settings_get(state: State<'_, SettingsState>) -> CoreResult<Settings> {
    Ok(state.current())
}

#[tauri::command]
pub fn settings_update(
    app: AppHandle,
    state: State<'_, SettingsState>,
    changes: SettingsChanges,
) -> CoreResult<Settings> {
    let mut current = state.current.lock().unwrap();
    let next = current.with(changes);
    state.store.save(&next)?;
    *current = next.clone();
    drop(current);

    apply_native_appearance(&app, &next);
    // The change is saved; a Window that misses the event still reads it on its next get.
    let _ = SettingsChanged(next.clone()).emit(&app);
    Ok(next)
}

fn apply_native_appearance(app: &AppHandle, settings: &Settings) {
    app.set_theme(match settings.appearance {
        Appearance::Light => Some(Theme::Light),
        Appearance::Dark => Some(Theme::Dark),
        Appearance::System => None,
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_update_changes_only_the_named_fields_and_bumps_the_revision() {
        let current = Settings {
            revision: 3,
            ..Settings::default()
        };

        let next = current.with(SettingsChanges {
            density: Some(Density::Roomy),
            dark_theme: Some("mine".into()),
            ..SettingsChanges::default()
        });

        let expected = Settings {
            density: Density::Roomy,
            dark_theme: "mine".into(),
            revision: 4,
            ..Settings::default()
        };
        assert_eq!(next, expected);
    }
}
