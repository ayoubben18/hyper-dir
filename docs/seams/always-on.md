# Always on

**Interface:**
- `always_on::setup(app)` runs after `window_view::setup`: registers the **Search hotkey**, builds the menu bar icon, applies launch at login. A login launch is told by the `--login` argument the login item passes; `lib.rs` reads it once and hands `Launch::Quiet` to `window_view::setup`.
- Reacts to `SettingsChanged` (`searchHotkey`, `launchAtLogin`: re-register, enable or disable) and `WindowsChanged` (rebuilds the menu's Window list). No write command for either; both are Settings fields.
- Resource `alwaysOn` (`always_on_get`, `AlwaysOnChanged`): `{ revision, hotkey: off | active | refused, loginItem: off | on | failed { message } }`.
- Hotkey press: notes whether hyper-dir was active, `window_view::reach(lastUsed)`, then `MenuRequested { action: toggleSearch { wasActive } }` to that Window. The UI calls `app_hide` only when `wasActive` and its Search field has focus; otherwise it opens Search with the query selected.
- Menu bar items go through `window_view` (`reach`, `open(everything)`, `window_focus`) and `MenuRequested`; Quit is `app.exit(0)`.

Invariants:
- Settings are the truth: at launch and on every change the hotkey and login item are set to match them; a refused hotkey stays in Settings and shows as `refused`.
- The hotkey and login item are never registered from the UI.

**Files:**
- `src-tauri/src/always_on/` — hotkey, menu bar icon, login item, status resource
**Adapters:** `tauri-plugin-global-shortcut`, `tauri-plugin-autostart` (LaunchAgent), Tauri's tray icon.
**Callers never:** import `tauri_plugin_global_shortcut`, `tauri_plugin_autostart` or `TrayIconBuilder` outside `src-tauri/src/always_on/`; use either plugin's JS package.
**Check:** `grep -rnE 'tauri_plugin_global_shortcut|tauri_plugin_autostart|TrayIconBuilder' src-tauri/src | grep -v '^src-tauri/src/always_on/'; grep -rn 'plugin-global-shortcut\|plugin-autostart' package.json src`
**Status:** introducing
