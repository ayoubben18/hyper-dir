# Change Map: Always on

## Planned — 2026-12-13, at task creation
_Predicted from missions 1–2. Not edited afterwards; drift is measured against it._

```
Always on (core)          [NEW]        M2
                          + always_on_get · app_hide · AlwaysOnChanged
                          └ will use   Window view (core) · Settings (SettingsChanged) · WindowsChanged
                                       · tauri-plugin-global-shortcut · tauri-plugin-autostart · tray icon
                          → owns the Search hotkey, the menu bar icon and the login item, kept in line
                            with Settings
        │
Window view (core)        [extended]   M1
                          + Reach (show · lastUsed) · Launch (Restore · Quiet)
                          ▲ will be called by  Always on · app entry (lib.rs)
                          → keeps the app alive with no Window, hides the Dock icon while none is open,
                            starts with none on a login launch, and fronts the last used Window
        │
Settings (core)           [touched]    M2
                          + searchHotkey · launchAtLogin
                          → stores the hotkey combination and the login switch
        │
Menu (core)               [touched]    M2
                          + toggleSearch { wasActive }
                          → `MenuRequested` gains the action the hotkey and menu bar icon send
        │
Search panel (UI)         [touched]    M2
                          → the hotkey opens it with the query selected, or hides the app when it
                            already had focus
        │
Shell (UI)                [extended]   M2
                          └ will use   Core bridge (alwaysOn resource)
                          → Settings gains an Always on section: hotkey recorder and Open at login

also planned: lib.rs (--login, run events) · Cargo.toml (two plugins, tray-icon) · icons/tray.png · bridge.rs · bindings.ts (generated) · tech-stack.md
```
