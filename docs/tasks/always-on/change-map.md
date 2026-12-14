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

## Actual — 2026-12-14, after review + doc sync (a8e6bca..16a2d7f)

```
Always on (core)          [NEW]        always_on/mod.rs · always_on/tray.rs · icons/tray.png
                          + setup · hotkey_plugin · login_item_plugin · always_on_get · app_hide
                          + AlwaysOn · AlwaysOnChanged · HotkeyStatus · LoginItemStatus · LOGIN_ARG
                          ▲ called by  app entry (lib.rs) · Core bridge
                          └ now uses   Window view · Settings · Menu · Blocking
                                       · tauri-plugin-global-shortcut · tauri-plugin-autostart · tray icon
                          → keeps the Search hotkey and the login item in line with Settings, reports
                            how that went, and runs the menu bar icon whose menu lists the open Windows
        │
Window view (core)        [touched]    lifecycle.rs · reach.rs · view.rs · mod.rs
                          + Launch · on_run_event · focused · request · MenuRequest · Reach::LastUsed
                          ▲ called by  Always on · app entry (lib.rs) · Menu
                          → outlives the last Window (exit prevented, Dock icon hidden at 0 Windows),
                            starts empty on a login launch, fronts or reopens the last used Window,
                            and stores a Window's `menuRequest` for it to act on once
        │
Shell (UI)                [extended]   settings-panel.tsx · shell.tsx · hotkey.ts · shell.css
                          + acceleratorOf · glyphsOf
                          └ now uses   Core bridge (alwaysOn, appHide)
                          → one menu handler serves events and stored `menuRequest`s; Settings gains an
                            Always on section with a key-cap recorder and an Open at login switch
        │
Core bridge (UI)          [extended]   always-on.ts · bindings.ts (generated)
                          + alwaysOn
                          → the `alwaysOn` resource, read on load and replaced on AlwaysOnChanged
        │
Settings (core)           [touched]    settings/mod.rs
                          → stores `searchHotkey` (absent keeps, null turns it off) and `launchAtLogin`
        │
Menu (core)               [touched]    menu.rs
                          → `MenuAction` gains `toggleSearch { wasActive }`; the focused Window comes
                            from `window_view::focused`
        │
Search panel (UI)         [touched]    search-panel.tsx
                          + searchFieldFocused
                          → answers whether its field has focus, so a second hotkey press hides the app
        │
Blocking (core)           [touched]    blocking.rs
                          + detach
                          ▲ called by  Always on · Window view · Open paths
                          → one fire-and-forget blocking thread for work nobody waits on

also touched: lib.rs · bridge.rs · open_paths (detach) · Cargo.toml / Cargo.lock · CONTEXT.md · tech-stack.md · seams (index, always-on, window-view) · tests (theme, resource) · task docs
```

## Drift — planned vs actual

| Module | Planned | Actual | |
|---|---|---|---|
| Always on (core) | `[NEW]` | `[NEW]` | as planned; `toggleSearch` reaches the Window through `window_view::request`, not an emitted `MenuRequested` |
| Window view (core) | `[extended]` | `[touched]` | lighter by the derivation (no new file); also gained `request` / `menuRequest` and `focused` beyond the plan's `Reach` and `Launch` |
| Settings (core) | `[touched]` | `[touched]` | as planned |
| Menu (core) | `[touched]` | `[touched]` | as planned |
| Search panel (UI) | `[touched]` | `[touched]` | as planned; the `toggleSearch` decision lives in Shell's menu handler, the panel only reports focus |
| Shell (UI) | `[extended]` | `[extended]` | as planned |
| Core bridge (UI) | tail only (`bindings.ts`) | `[extended]` | **unplanned row** — M2 added the `alwaysOn` resource (`src/core/always-on.ts`); same as open-from-cli: the plan drew the bridge as plumbing again |
| Blocking (core) | — | `[touched]` | **unplanned** — review-implementation extracted `detach` for five fire-and-forget `spawn_blocking` copies (M1, M2, open_paths) |

**Read**: the task landed where it was planned. The one design change is the delivery: requests from the hotkey and the menu bar icon are stored in the Window view (`menuRequest`) instead of emitted, the rule open-from-cli found. Two thin unplanned rows: the bridge resource every new core capability needs (third task running — the next plan should draw it as a row), and a post-review helper in Blocking.
