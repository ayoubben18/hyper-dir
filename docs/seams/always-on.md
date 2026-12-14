# Always on

**Interface:**
- `lib.rs` registers `always_on::hotkey_plugin()` and `always_on::launch_at_login_plugin()`; `always_on::setup(app)` runs after `window_view::setup`: registers the **Search hotkey**, builds the menu bar icon, applies **Launch at login**. That launch is told by `always_on::LOGIN_ARG` (`--login`), which the LaunchAgent passes; `lib.rs` reads it once and hands `Launch::AtLogin` to `window_view::setup`.
- Reacts to `SettingsChanged` (`searchHotkey`, `launchAtLogin`: re-register, enable or disable; a `refused` hotkey is retried on every change) and `WindowsChanged` (rebuilds the menu's Window list). No write command for either; both are Settings fields.
- Resource `alwaysOn` (`always_on_get`, `AlwaysOnChanged`): `{ revision, hotkey: off | active | refused, launchAtLogin: off | on | failed { message } }`.
- Hotkey press (key-down): notes whether hyper-dir was active, `window_view::reach(ask(toggleSearch { wasActive }))`: the last used Window's `menuRequest` (an event to a Window just opened is lost). The UI calls `app_hide` only when `wasActive` and the Spotlight field has focus; otherwise it opens the Spotlight with the query selected.
- Menu bar items go through `window_view` (`reach`: `show(everything)`, `lastUsed`, `ask` for Search and Settings…; `focus`); Quit is `app.exit(0)`. Item ids start `tray:`, never an action's JSON.

Invariants:
- Settings are the truth: at launch and on every change the hotkey and Launch at login are set to match them; a refused hotkey stays in Settings and shows as `refused`.
- The hotkey and Launch at login are never registered from the UI. `Applied::follow` decides what to register through the `AlwaysOnOs` trait (plugins in the app, a fake in tests).

**Files:**
- `src-tauri/src/always_on/` — hotkey, menu bar icon, Launch at login, status resource
**Adapters:** `tauri-plugin-global-shortcut`, `tauri-plugin-autostart` (LaunchAgent), Tauri's tray icon.
**Callers never:** import `tauri_plugin_global_shortcut`, `tauri_plugin_autostart` or `TrayIconBuilder` outside `src-tauri/src/always_on/`; use either plugin's JS package.
**Check:** `grep -rnE 'tauri_plugin_global_shortcut|tauri_plugin_autostart|TrayIconBuilder' src-tauri/src | grep -v '^src-tauri/src/always_on/'; grep -rn 'plugin-global-shortcut\|plugin-autostart' package.json src`
**Status:** settled
