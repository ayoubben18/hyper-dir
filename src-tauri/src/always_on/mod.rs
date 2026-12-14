//! Always on: the Search hotkey, the menu bar icon and the login item. The Settings are the
//! truth: at launch and on every `SettingsChanged` the hotkey is registered (or not) and the
//! login item enabled (or not) to match them; `alwaysOn` says how that went. Windows are
//! reached only through `window_view`.

mod tray;

use serde::Serialize;
use specta::Type;
use std::sync::Mutex;
use tauri::plugin::TauriPlugin;
use tauri::{AppHandle, Manager, Wry};
use tauri_plugin_autostart::{MacosLauncher, ManagerExt};
use tauri_plugin_global_shortcut::{GlobalShortcutExt, ShortcutState};
use tauri_specta::Event;

use crate::error::{CoreError, CoreErrorKind, CoreResult};
use crate::menu::MenuAction;
use crate::revision;
use crate::settings::{Settings, SettingsChanged, SettingsState};
use crate::window_view::{self, Reach, WindowsChanged};

/// The argument the login item launches hyper-dir with: that launch starts quietly.
pub const LOGIN_ARG: &str = "--login";

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct AlwaysOn {
    /// From `revision::next()` at the read.
    pub revision: u32,
    pub hotkey: HotkeyStatus,
    pub login_item: LoginItemStatus,
}

#[derive(Debug, Clone, PartialEq, Serialize, Type)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum HotkeyStatus {
    /// No Search hotkey in the Settings.
    Off,
    Active,
    /// macOS refused the Settings' combination (another app holds it, or it does not
    /// parse); it stays in the Settings.
    Refused,
}

#[derive(Debug, Clone, PartialEq, Serialize, Type)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum LoginItemStatus {
    Off,
    On,
    /// Writing or removing the LaunchAgent failed.
    Failed {
        message: String,
    },
}

/// Emitted to every Window when the hotkey or the login item changed.
#[derive(Debug, Clone, Serialize, Type, Event)]
pub struct AlwaysOnChanged(pub AlwaysOn);

pub struct AlwaysOnState(Mutex<Applied>);

/// What the Settings last asked for and how it went.
struct Applied {
    search_hotkey: Option<String>,
    /// `None` until launch applies it.
    launch_at_login: Option<bool>,
    hotkey: HotkeyStatus,
    login_item: LoginItemStatus,
}

impl Applied {
    fn read(&self) -> AlwaysOn {
        AlwaysOn {
            revision: revision::next(),
            hotkey: self.hotkey.clone(),
            login_item: self.login_item.clone(),
        }
    }

    /// The registered combination, for the menu bar's Search item.
    fn active_hotkey(&self) -> Option<String> {
        (self.hotkey == HotkeyStatus::Active)
            .then(|| self.search_hotkey.clone())
            .flatten()
    }
}

/// The global-shortcut plugin; a press of the Search hotkey toggles search.
pub fn hotkey_plugin() -> TauriPlugin<Wry> {
    tauri_plugin_global_shortcut::Builder::new()
        .with_handler(|app, _, event| {
            if event.state == ShortcutState::Pressed {
                toggle_search(app, was_active(app));
            }
        })
        .build()
}

/// The autostart plugin: a LaunchAgent in `~/Library/LaunchAgents` passing `LOGIN_ARG`.
pub fn login_item_plugin() -> TauriPlugin<Wry> {
    tauri_plugin_autostart::init(MacosLauncher::LaunchAgent, Some(vec![LOGIN_ARG]))
}

/// Call after `settings::setup` and `window_view::setup`, with both plugins registered.
pub fn setup(app: &AppHandle) -> tauri::Result<()> {
    app.manage(AlwaysOnState(Mutex::new(Applied {
        search_hotkey: None,
        launch_at_login: None,
        hotkey: HotkeyStatus::Off,
        login_item: LoginItemStatus::Off,
    })));
    follow_settings(app, &app.state::<SettingsState>().current());
    tray::build(
        app,
        &window_view::windows(app).windows,
        active_hotkey(app).as_deref(),
    )?;
    let handle = app.clone();
    SettingsChanged::listen_any(app, move |event| {
        let (app, settings) = (handle.clone(), event.payload.0.clone());
        // The plugin registers on the main thread and blocks until it has; doing all of it
        // there keeps that wait from ever holding `AlwaysOnState`'s lock.
        let _ = handle.run_on_main_thread(move || follow_settings(&app, &settings));
    });
    let handle = app.clone();
    WindowsChanged::listen_any(app, move |event| {
        tray::rebuild(
            &handle,
            &event.payload.0.windows,
            active_hotkey(&handle).as_deref(),
        );
    });
    Ok(())
}

#[tauri::command]
pub fn always_on_get(state: tauri::State<'_, AlwaysOnState>) -> CoreResult<AlwaysOn> {
    Ok(state.0.lock().unwrap().read())
}

/// Hides hyper-dir; macOS brings the previous app forward.
#[tauri::command]
pub fn app_hide(app: AppHandle) -> CoreResult<()> {
    #[cfg(target_os = "macos")]
    app.hide()
        .map_err(|error| CoreError::new(CoreErrorKind::Io, error.to_string()))?;
    #[cfg(not(target_os = "macos"))]
    let _ = app;
    Ok(())
}

/// Makes the hotkey and the login item match `settings` where they differ from what was
/// last applied.
fn follow_settings(app: &AppHandle, settings: &Settings) {
    let state = app.state::<AlwaysOnState>();
    let mut applied = state.0.lock().unwrap();
    let hotkey_changed = applied.search_hotkey != settings.search_hotkey;
    if hotkey_changed {
        if let Some(old) = applied.active_hotkey() {
            let _ = app.global_shortcut().unregister(old.as_str());
        }
        applied.hotkey = hotkey_status(settings.search_hotkey.as_deref(), |combination| {
            app.global_shortcut().register(combination)
        });
        applied.search_hotkey = settings.search_hotkey.clone();
    }
    let login_changed = applied.launch_at_login != Some(settings.launch_at_login);
    if login_changed {
        let on = settings.launch_at_login;
        let autolaunch = app.autolaunch();
        let result = if on {
            autolaunch.enable()
        } else {
            autolaunch.disable()
        };
        applied.login_item = login_item_status(on, result.map_err(|error| error.to_string()));
        applied.launch_at_login = Some(on);
    }
    if !hotkey_changed && !login_changed {
        return;
    }
    let next = applied.read();
    let hotkey = applied.active_hotkey();
    drop(applied);
    if hotkey_changed {
        tray::rebuild(app, &window_view::windows(app).windows, hotkey.as_deref());
    }
    // A Window that misses the event still reads the state on its next get.
    let _ = AlwaysOnChanged(next).emit(app);
}

fn hotkey_status<E>(
    combination: Option<&str>,
    register: impl FnOnce(&str) -> Result<(), E>,
) -> HotkeyStatus {
    match combination.map(register) {
        None => HotkeyStatus::Off,
        Some(Ok(())) => HotkeyStatus::Active,
        Some(Err(_)) => HotkeyStatus::Refused,
    }
}

fn login_item_status(on: bool, result: Result<(), String>) -> LoginItemStatus {
    match result {
        Err(message) => LoginItemStatus::Failed { message },
        Ok(()) if on => LoginItemStatus::On,
        Ok(()) => LoginItemStatus::Off,
    }
}

fn active_hotkey(app: &AppHandle) -> Option<String> {
    app.state::<AlwaysOnState>()
        .0
        .lock()
        .unwrap()
        .active_hotkey()
}

/// Whether hyper-dir is the active app: one of its Windows has focus.
fn was_active(app: &AppHandle) -> bool {
    (app.webview_windows().values()).any(|window| window.is_focused().unwrap_or(false))
}

/// The last used Window (reopened if none is open) is asked to toggle its Search panel.
/// `was_active` is read before reaching, which focuses hyper-dir.
fn toggle_search(app: &AppHandle, was_active: bool) {
    ask_last_used(app, MenuAction::ToggleSearch { was_active });
}

/// Reaches the last used Window off the main thread (it may build Windows) and stores
/// `action` in its view. Nobody waits on a menu bar click or a hotkey to hear it failed.
fn ask_last_used(app: &AppHandle, action: MenuAction) {
    let app = app.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let _ = window_view::reach(&app, Reach::LastUsed)
            .and_then(|label| window_view::request(&app, &label, action));
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_refused_search_hotkey_reads_refused_and_no_hotkey_reads_off() {
        let refused = hotkey_status(Some("Ctrl+Alt+Space"), |combination| {
            assert_eq!(combination, "Ctrl+Alt+Space");
            Err("in use")
        });
        assert_eq!(refused, HotkeyStatus::Refused);
        let active = hotkey_status(Some("Ctrl+Alt+Space"), |_| Ok::<(), &str>(()));
        assert_eq!(active, HotkeyStatus::Active);
        let off = hotkey_status(None, |_| -> Result<(), &str> {
            panic!("nothing to register")
        });
        assert_eq!(off, HotkeyStatus::Off);
    }

    #[test]
    fn a_login_item_that_could_not_be_written_reads_failed_with_its_message() {
        let failed = LoginItemStatus::Failed {
            message: "Operation not permitted".into(),
        };
        assert_eq!(
            login_item_status(true, Err("Operation not permitted".into())),
            failed
        );
        assert_eq!(
            login_item_status(false, Err("Operation not permitted".into())),
            failed
        );
        assert_eq!(login_item_status(true, Ok(())), LoginItemStatus::On);
        assert_eq!(login_item_status(false, Ok(())), LoginItemStatus::Off);
    }
}
