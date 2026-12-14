# Task: Always on

**Status**: In dev
**Type**: Full-stack
**Created**: 2026-12-13
**Roadmap**: mac-daily-driver (depends on window-views, cross-project-search)

## Problem
hyper-dir quits when its last Window closes, doesn't start with the Mac, and can only be reached by switching to it. It can't be the app that is always there.

## Outcome
hyper-dir keeps running in the menu bar when the last Window closes, can start at login, and ⌃⌥Space from any app opens search in the last used Window; pressed again from that search, it goes back to the previous app.

## Constraints / Notes
- No Window open: the app keeps running, the Dock icon is hidden (and out of ⌘Tab) until a Window opens. The last closed view is kept (window-views). ⌘Q and the menu bar's Quit quit for real; every view is kept.
- Saved Windows come back (every stored view) on the first hotkey press, menu bar action, or relaunch from Finder / Spotlight after a quiet start or after the last Window closed.
- Search hotkey: default `Ctrl+Alt+Space`, a Settings field; Settings row records a new combination or clears it (off). A combination macOS refuses stays in Settings and the row says "In use by another app".
- Hotkey press: last focused Window to the front (or saved Windows reopened), Search panel open, field focused, query selected. If that Window's Search field already has focus while hyper-dir is active, hyper-dir hides and the previous app comes forward. With hyper-dir in front and focus elsewhere, it opens search in that Window.
- Menu bar icon menu: Search All Projects ⌃⌥Space · New Window (an `everything` Window; the popover needs a Window) · open Windows (click focuses) or "Reopen last window" when none · Settings… · Quit hyper-dir. Template (monochrome) icon.
- Launch at login: Settings switch, off by default. A login launch starts quietly: no Window, no Dock icon. A manual launch restores every Window as before. Told apart by the `--login` argument the LaunchAgent passes.
- Settings are the truth: at launch and on change the hotkey and login item are made to match.
- Out of scope: a floating search box; the hotkey doing anything but search.
- Builds on planned, not yet built, shapes: window-views' `lifecycle.rs`, `WindowsChanged`, `window_focus`; open-from-cli's `reach`; cross-project-search's `MenuRequested` and Search panel. If one hasn't landed when this runs, stop and say which.
- Outside the blast radius: `lib.rs`'s run loop gains a third `RunEvent` consumer (open-from-cli's `Opened`, this task's `ExitRequested` / `Reopen`); fine at three, a dispatch table if it grows.

## Architecture
Fit. window-views made `window_view` the only owner of Windows and open-from-cli gave outside callers `reach`; staying alive, the Dock icon and "the last used Window" are about Windows existing, so they go inside `window_view`. The new OS integrations (hotkey, menu bar icon, login item) sit in one new module that reacts to Settings and reaches Windows only through `reach`.

```
login item --login ──▶ lib.rs ── Launch::Quiet ──▶ window_view::setup (no Window)
⌃⌥Space ─▶ always_on ── reach(lastUsed) ──▶ window_view ── focus or reopen stored views
   │                     MenuRequested{toggleSearch{wasActive}} ──▶ that Window's Search panel ──(wasActive + focused)── app_hide
menu bar icon ─▶ always_on ── reach / open(everything) / window_focus / MenuRequested / exit
SettingsChanged ─▶ always_on ── hotkey + login item ──▶ alwaysOn status ──▶ Settings rows
last Window closed ─▶ window_view lifecycle: no exit, Dock icon hidden; first Window ─▶ Dock icon shown
```

## Placement
- quiet launch, no quit on last close, Dock icon policy, last focused Window, `reach(Reach::lastUsed)`, Finder relaunch (`RunEvent::Reopen`) → extend `window_view` / `lifecycle.rs` (seam `docs/seams/window-view.md`, option "a last-used reach target" picked 2026-12-13; critique-plan: `reach` takes `Reach = show(Opening) | lastUsed`, so `open` and `window_open` never see it)
- hotkey, menu bar icon, login item, status resource, `app_hide` → introduce `src-tauri/src/always_on/` (seam `docs/seams/always-on.md`)
- `searchHotkey`, `launchAtLogin` → extend Settings (two fields)
- toggle search → extend cross-project-search's `MenuRequested` with `toggleSearch { wasActive }`, `wasActive` read in `always_on` before reaching (critique-plan 2026-12-13); the Search panel handles it
- open-Windows list in the menu → reuse `WindowsChanged`
- Settings rows → extend `src/shell/settings-panel.tsx`; hotkey recorder built (key press → accelerator string)
- global hotkey → adopt `tauri-plugin-global-shortcut@2.4.1` behind Always on (checked 2026-12-13)
- launch at login → adopt `tauri-plugin-autostart@2.7.0`, LaunchAgent, arg `--login`, behind Always on (checked 2026-12-13)
- menu bar icon → covered: Tauri 2.13.0 `tray-icon` feature; activation policy and `hide` covered by Tauri

## Adopt or Build
Checked 2026-12-13.

| Piece | Verdict | Library | Why |
| --- | --- | --- | --- |
| Search hotkey | adopt | tauri-plugin-global-shortcut@2.4.1 | official, released 2026-10-10, 3.2M recent, Apache-2.0/MIT, 0 advisories, tauri ^2.12, MSRV 1.90; refused registration is an error |
| ↳ | lost | global-hotkey@0.11.0 directly | same engine; own event-loop wiring |
| launch at login | adopt | tauri-plugin-autostart@2.7.0 (LaunchAgent) | official, released 2026-10-01, 3.5M recent, 0 advisories; passes `--login` |
| ↳ | lost | smappservice-rs@0.1.3 · auto-launch@0.6.1 | no release since 2025-05, no launch args · what the plugin wraps |
| menu bar icon | covered | Tauri 2.13.0 `tray-icon` (tray-icon@0.27.0 in Cargo.lock) | built in |
| Dock icon, hide | covered | Tauri 2.13.0 | `set_activation_policy`, `AppHandle::hide`, `RunEvent::Reopen` |
| hotkey recorder | build | none | ~30 lines |

## UI Spec
Hand-written (tweak to existing UI; prototype-ui skipped). Settings panel gains an "Always on" section in the panel's row style: "Search hotkey" row with the combination as a key-cap button (click, press keys, Esc cancels) and Clear, "In use by another app" under it when refused; "Open at login" switch, its error under it. The menu bar menu is native.

## Missions
- [x] Mission 1: Windows outlive the last close — verify: build
  - `lib.rs`: `--login` in the args → `window_view::setup(app, Launch::Quiet)`, else `Launch::Restore`
  - `window_view/lifecycle.rs`: `RunEvent::ExitRequested { code: None }` prevented; activation policy Accessory at 0 Windows, Regular from the first; last focused label tracked; `RunEvent::Reopen` with no Window → `reach(lastUsed)`
  - `reach` takes `Reach = show(Opening) | lastUsed` (open-from-cli's callers wrap in `show`); `lastUsed`: focus the last focused Window, or open every stored view and return the last used
  - tech-stack: drop "Closing the Window quits"
- [x] Mission 2: Search hotkey, menu bar icon and launch at login — verify: build
  - install `tauri-plugin-global-shortcut = "=2.4.1"`, `tauri-plugin-autostart = "=2.7.0"`; Tauri feature `tray-icon`; template icon `src-tauri/icons/tray.png`
  - Settings: `searchHotkey: Option<String>` (default `Ctrl+Alt+Space`), `launchAtLogin: bool` (false)
  - `src-tauri/src/always_on/`: setup after `window_view::setup`; reacts to `SettingsChanged` (register / unregister, enable / disable with `--login`); `alwaysOn` resource + `AlwaysOnChanged`; hotkey → was-active check, `reach(lastUsed)` + `MenuRequested { toggleSearch { wasActive } }`; `app_hide`; menu bar menu, rebuilt on `WindowsChanged`
  - UI: Search panel handles `toggleSearch` (`wasActive` + focused field → `app_hide`, else open, focus, select); Settings "Always on" section per the UI Spec
  - `bridge.rs`, `pnpm bindings`; tech-stack (packages, commands, events, LaunchAgent in `~/Library/LaunchAgents`)

## Mission Summaries
_Filled in as each mission completes._

### Mission 1: Windows outlive the last close — done
- What changed: `lib.rs` reads `--login` once → `window_view::setup(app, Launch::Quiet | Restore)`; its run loop calls `window_view::on_run_event(app, &event)` before the `Opened` dispatch. `window_view/lifecycle.rs`: `Launch { Restore, Quiet }` + `launch` (Quiet sets Accessory, opens nothing; `restore` now private); `on_run_event` prevents `ExitRequested { code: None }` and, on `Reopen { has_visible_windows: false }`, runs `reach(LastUsed)` on a blocking thread; `last_used` (last focused if open, else any open, else `restore` then the last focused stored view, else the first); `show_dock_icon` (the only `set_activation_policy`) called from `refresh` with the open count; `WindowEvent::Focused(true)` records the label in `WindowViewState.last_focused`. `reach.rs`: `Reach::LastUsed` → `lifecycle::last_used`. tech-stack Constraints line rewritten.
- Decisions / shortcuts: `Reopen` keys on `has_visible_windows: false` (so all-minimized Windows are fronted too), not on 0 Windows. `last_focused` is never cleared; `last_used` checks it against open Windows / stored views. `code: Some(_)` (`exit(n)`, restart) is not prevented; ⌘Q is NSApp `terminate:` and sends no `ExitRequested`. Seam doc already matched; unchanged (Status still "introducing"). Tauri API checked in the tauri 2.13.0 / tauri-runtime-wry 2.13.0 / muda 0.22.2 sources, not context7.
- Verified: `cargo fmt --check`, `cargo clippy --all-targets -D warnings`, `cargo test` (108 passed, incl. `committed_bindings_are_current`), `pnpm typecheck`, `pnpm lint`, `check-docs.js` (0 failing) — all green. No tests edited; app not run.

### Mission 2: Search hotkey, menu bar icon and launch at login — done
- What changed: `Cargo.toml` `tauri-plugin-global-shortcut =2.4.1`, `tauri-plugin-autostart =2.7.0`, Tauri features `tray-icon`, `image-png`; `icons/tray.png` (44×44 template, two folders). Settings `searchHotkey: Option<String>` (default `Ctrl+Alt+Space`), `launchAtLogin: bool`; `SettingsChanges.searchHotkey: Option<Option<String>>` via `deserialize_with = "present"` (absent keep, `null` off), typed `searchHotkey?: string | null`. New `always_on/` (`mod.rs`: `LOGIN_ARG`, `hotkey_plugin()`, `login_item_plugin()`, `setup`, `AlwaysOnState`, `always_on_get` → `AlwaysOn { revision, hotkey: {kind: off|active|refused}, loginItem: {kind: off|on|failed, message} }`, `AlwaysOnChanged`, `app_hide`, pure `hotkey_status` / `login_item_status`; `tray.rs`: `TrayAction` with `tray:` ids and `of`, pure `window_items(&[OpenWindow])`, `build` / `rebuild`). `menu.rs` `MenuAction::ToggleSearch { wasActive }` (`{ toggleSearch: { wasActive } }`). `window_view`: `WindowView.menu_request: Option<MenuRequest { action, at }>` (skip_deserializing like `landing`), `WindowView::request`, `window_view::request(app, label, action)` through `change`; re-exports `open`, `focus`, `windows`. `lib.rs` registers both plugins, `always_on::setup` after `window_view::setup`. UI: `src/core/always-on.ts` resource; `shell.tsx` one `onMenu(action)` for `menuRequested` and `menuRequest` (`useEachNew`); `toggleSearch`: `wasActive` + `searchFieldFocused()` (exported from `search-panel.tsx`) → `app_hide`, else Search panel + `searchAsked` bump (focus + select); `src/shell/hotkey.ts` `acceleratorOf` (KeyboardEvent → `Ctrl+Alt+Super+Shift+Key`) and `glyphsOf` (`⌃⌥Space`); Settings "Always on" section (key-cap recorder, Clear, "In use by another app", "Open at login" switch + failure message), `.keycap` / `.switch` CSS. Docs: tech-stack, both seams.
- Decisions / shortcuts: toggleSearch and the menu bar's Settings… reach the Window as stored view state (`menuRequest`, stamped `at`) instead of an emitted `MenuRequested`, because an event to a Window that has just opened is lost (open-from-cli's finding). `follow_settings` always runs on the main thread (`run_on_main_thread` from the `SettingsChanged` listener): the plugin registers on the main thread and blocks, so it never waits while another thread holds `AlwaysOnState`. The login item is enabled / disabled on every launch to match Settings (enable rewrites the plist, so a moved app is followed; disable with no plist is a no-op). Tray ids start `tray:` so `menu::on_event`, which sees tray events too, passes over them. The tray's Search item shows the active hotkey as accelerator text, falling back to none if muda rejects it. `TrayIconBuilder::icon_templated` (2.13.0 deprecates `icon_as_template`). The tray is built after the hotkey so its first menu shows it. Unseeded `alwaysOnGet` in existing Settings panel tests renders "Unavailable"; tests still pass.
- Verified: `cargo fmt --check`, `cargo clippy --all-targets -D warnings`, `cargo test` (108 passed, incl. `committed_bindings_are_current` after `pnpm bindings`), `pnpm typecheck`, `pnpm lint`, `pnpm build`, `pnpm test` (39 passed), both seam Check greps empty, `check-docs.js` 0 failing. Edited existing tests: Settings fixtures in `src/core/resource.test.tsx`, `src/theme/theme.test.ts`, `src/shell/settings-panel.test.tsx` gained `searchHotkey`, `launchAtLogin`. App not run; no login item or hotkey registered on this Mac.

## Protected
_Filled in by the protect step after the last mission._
