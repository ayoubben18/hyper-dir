//! Always on: the Search hotkey, the menu bar icon and Launch at login. The Settings are the
//! truth: at launch and on every `SettingsChanged` the hotkey is registered (or not) and
//! Launch at login turned on (or off) to match them; `alwaysOn` says how that went. Windows
//! are reached only through `window_view`.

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

/// The argument Launch at login starts hyper-dir with: that launch opens no Window.
pub const LOGIN_ARG: &str = "--login";

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct AlwaysOn {
    /// From `revision::next()` at the read.
    pub revision: u32,
    pub hotkey: HotkeyStatus,
    pub launch_at_login: LaunchAtLoginStatus,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Type)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum HotkeyStatus {
    /// No Search hotkey in the Settings.
    #[default]
    Off,
    Active,
    /// macOS refused the Settings' combination (another app holds it, or it does not
    /// parse); it stays in the Settings and is tried again on the next Settings change.
    Refused,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Type)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum LaunchAtLoginStatus {
    #[default]
    Off,
    On,
    /// Writing or removing the LaunchAgent failed.
    Failed {
        message: String,
    },
}

/// Emitted to every Window when the hotkey or Launch at login changed.
#[derive(Debug, Clone, Serialize, Type, Event)]
pub struct AlwaysOnChanged(pub AlwaysOn);

pub struct AlwaysOnState(Mutex<Applied>);

/// What macOS is asked to do; the plugins in the app, a recording fake in tests.
trait AlwaysOnOs {
    fn register(&mut self, combination: &str) -> Result<(), String>;
    fn unregister(&mut self, combination: &str);
    fn set_launch_at_login(&mut self, on: bool) -> Result<(), String>;
}

/// The global-shortcut and autostart plugins.
struct Plugins<'a>(&'a AppHandle);

impl AlwaysOnOs for Plugins<'_> {
    fn register(&mut self, combination: &str) -> Result<(), String> {
        let shortcuts = self.0.global_shortcut();
        shortcuts
            .register(combination)
            .map_err(|error| error.to_string())
    }

    fn unregister(&mut self, combination: &str) {
        let _ = self.0.global_shortcut().unregister(combination);
    }

    fn set_launch_at_login(&mut self, on: bool) -> Result<(), String> {
        let autolaunch = self.0.autolaunch();
        let result = if on {
            autolaunch.enable()
        } else {
            autolaunch.disable()
        };
        result.map_err(|error| error.to_string())
    }
}

/// What the Settings last asked for and how it went.
#[derive(Default)]
struct Applied {
    search_hotkey: Option<String>,
    /// `None` until launch applies it.
    launch_at_login: Option<bool>,
    hotkey: HotkeyStatus,
    launch_at_login_status: LaunchAtLoginStatus,
}

/// What `Applied::follow` changed.
#[derive(Debug, PartialEq)]
struct Followed {
    /// Something the UI reads changed: emit `AlwaysOnChanged`.
    status_changed: bool,
    /// The registered combination changed: the menu bar's Search item shows it.
    hotkey_changed: bool,
}

impl Applied {
    fn read(&self) -> AlwaysOn {
        AlwaysOn {
            revision: revision::next(),
            hotkey: self.hotkey.clone(),
            launch_at_login: self.launch_at_login_status.clone(),
        }
    }

    /// The registered combination, for the menu bar's Search item.
    fn active_hotkey(&self) -> Option<String> {
        (self.hotkey == HotkeyStatus::Active)
            .then(|| self.search_hotkey.clone())
            .flatten()
    }

    /// Makes the hotkey and Launch at login match `settings` where they differ from what
    /// was last applied. A refused hotkey is registered again on every call, so saving the
    /// same combination retries it.
    fn follow(&mut self, settings: &Settings, os: &mut impl AlwaysOnOs) -> Followed {
        let (was_active, was_hotkey, was_login) = (
            self.active_hotkey(),
            self.hotkey.clone(),
            self.launch_at_login_status.clone(),
        );
        let hotkey_asked = self.search_hotkey != settings.search_hotkey;
        if hotkey_asked || self.hotkey == HotkeyStatus::Refused {
            if let Some(old) = self.active_hotkey() {
                os.unregister(&old);
            }
            self.hotkey = hotkey_status(settings.search_hotkey.as_deref(), |combination| {
                os.register(combination)
            });
            self.search_hotkey = settings.search_hotkey.clone();
        }
        let login_asked = self.launch_at_login != Some(settings.launch_at_login);
        if login_asked {
            let on = settings.launch_at_login;
            self.launch_at_login_status = launch_at_login_status(on, os.set_launch_at_login(on));
            self.launch_at_login = Some(on);
        }
        Followed {
            status_changed: hotkey_asked
                || login_asked
                || self.hotkey != was_hotkey
                || self.launch_at_login_status != was_login,
            hotkey_changed: self.active_hotkey() != was_active,
        }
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

/// The autostart plugin behind Launch at login: a LaunchAgent in `~/Library/LaunchAgents`
/// passing `LOGIN_ARG`.
pub fn launch_at_login_plugin() -> TauriPlugin<Wry> {
    tauri_plugin_autostart::init(MacosLauncher::LaunchAgent, Some(vec![LOGIN_ARG]))
}

/// Call after `settings::setup` and `window_view::setup`, with both plugins registered.
pub fn setup(app: &AppHandle) -> tauri::Result<()> {
    app.manage(AlwaysOnState(Mutex::new(Applied::default())));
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

/// Applies `settings` through the plugins, then tells the menu bar and the Windows.
fn follow_settings(app: &AppHandle, settings: &Settings) {
    let state = app.state::<AlwaysOnState>();
    let mut applied = state.0.lock().unwrap();
    let followed = applied.follow(settings, &mut Plugins(app));
    if !followed.status_changed && !followed.hotkey_changed {
        return;
    }
    let next = applied.read();
    let hotkey = applied.active_hotkey();
    drop(applied);
    if followed.hotkey_changed {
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

fn launch_at_login_status(on: bool, result: Result<(), String>) -> LaunchAtLoginStatus {
    match result {
        Err(message) => LaunchAtLoginStatus::Failed { message },
        Ok(()) if on => LaunchAtLoginStatus::On,
        Ok(()) => LaunchAtLoginStatus::Off,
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
    window_view::focused(app).is_some()
}

/// The last used Window (reopened if none is open) is asked to toggle its Spotlight.
/// `was_active` is read before reaching, which focuses hyper-dir.
fn toggle_search(app: &AppHandle, was_active: bool) {
    ask_last_used(app, MenuAction::ToggleSearch { was_active });
}

/// Asks the last used Window (reopened if none is open) to act on `action`.
fn ask_last_used(app: &AppHandle, action: MenuAction) {
    window_view::reach(app, Reach::Ask(action));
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
    fn launch_at_login_that_could_not_be_written_reads_failed_with_its_message() {
        let failed = LaunchAtLoginStatus::Failed {
            message: "Operation not permitted".into(),
        };
        assert_eq!(
            launch_at_login_status(true, Err("Operation not permitted".into())),
            failed
        );
        assert_eq!(
            launch_at_login_status(false, Err("Operation not permitted".into())),
            failed
        );
        assert_eq!(
            launch_at_login_status(true, Ok(())),
            LaunchAtLoginStatus::On
        );
        assert_eq!(
            launch_at_login_status(false, Ok(())),
            LaunchAtLoginStatus::Off
        );
    }

    /// Records every call; refuses the combinations in `held` (another app holds them).
    #[derive(Default)]
    struct FakeOs {
        held: Vec<String>,
        calls: Vec<String>,
    }

    impl AlwaysOnOs for FakeOs {
        fn register(&mut self, combination: &str) -> Result<(), String> {
            self.calls.push(format!("register {combination}"));
            if self.held.iter().any(|held| held == combination) {
                Err("in use".into())
            } else {
                Ok(())
            }
        }

        fn unregister(&mut self, combination: &str) {
            self.calls.push(format!("unregister {combination}"));
        }

        fn set_launch_at_login(&mut self, on: bool) -> Result<(), String> {
            self.calls.push(format!("launch at login {on}"));
            Ok(())
        }
    }

    fn asking(hotkey: Option<&str>) -> Settings {
        Settings {
            search_hotkey: hotkey.map(String::from),
            ..Settings::default()
        }
    }

    #[test]
    fn a_refused_hotkey_is_tried_again_when_the_same_combination_is_saved() {
        let mut applied = Applied::default();
        let mut os = FakeOs {
            held: vec!["Ctrl+Alt+Space".into()],
            ..FakeOs::default()
        };
        let settings = asking(Some("Ctrl+Alt+Space"));

        applied.follow(&settings, &mut os);
        assert_eq!(applied.hotkey, HotkeyStatus::Refused);

        // Still held: tried again, nothing the UI or the menu bar shows changed.
        let still = applied.follow(&settings, &mut os);
        assert_eq!(
            still,
            Followed {
                status_changed: false,
                hotkey_changed: false
            }
        );

        // The other app let go of it.
        os.held.clear();
        let freed = applied.follow(&settings, &mut os);
        assert_eq!(applied.hotkey, HotkeyStatus::Active);
        assert_eq!(
            freed,
            Followed {
                status_changed: true,
                hotkey_changed: true
            }
        );
        assert_eq!(
            os.calls,
            [
                "register Ctrl+Alt+Space",
                "launch at login false",
                "register Ctrl+Alt+Space",
                "register Ctrl+Alt+Space",
            ]
        );
    }

    #[test]
    fn an_active_hotkey_is_left_alone_until_the_settings_change_it() {
        let mut applied = Applied::default();
        let mut os = FakeOs::default();
        applied.follow(&asking(Some("Ctrl+Alt+Space")), &mut os);
        os.calls.clear();

        let same = applied.follow(&asking(Some("Ctrl+Alt+Space")), &mut os);
        assert_eq!(
            same,
            Followed {
                status_changed: false,
                hotkey_changed: false
            }
        );
        assert!(os.calls.is_empty());

        let moved = applied.follow(&asking(Some("Cmd+Shift+K")), &mut os);
        assert_eq!(
            moved,
            Followed {
                status_changed: true,
                hotkey_changed: true
            }
        );
        assert_eq!(
            os.calls,
            ["unregister Ctrl+Alt+Space", "register Cmd+Shift+K"]
        );

        os.calls.clear();
        applied.follow(&asking(None), &mut os);
        assert_eq!(applied.hotkey, HotkeyStatus::Off);
        assert_eq!(os.calls, ["unregister Cmd+Shift+K"]);
    }
}
