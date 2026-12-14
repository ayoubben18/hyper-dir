# Post-Implementation Review: Always on
**Reviewed**: 2026-12-14   **Scope**: missions 1–2 + protect / commits a8e6bca..505c431

## Applied — safe fixes ✅ (commit 923bf04)
- [reusability-inspector] one `window_view::focused(app)` replaces four copies of the focused-Window lookup (`always_on::was_active`, `menu::on_event`, `lifecycle::frontmost`, `lifecycle::cascaded`); `always_on` no longer walks native Windows itself — src-tauri/src/window_view/lifecycle.rs, menu.rs, always_on/mod.rs
- [reusability-inspector, cleaner-architecture] `blocking::detach` beside `off_main` replaces five hand-written fire-and-forget `spawn_blocking` copies (hotkey, tray New Window / Reopen, `RunEvent::Reopen`, `open_paths::spawn`) — src-tauri/src/blocking.rs and its callers

## Open — need your judgment ⬜
### ✅ [cleaner-architecture] A refused hotkey can't be retried in the same session
- **Files**: src-tauri/src/always_on/mod.rs (`follow_settings`, `Applied`)
- **Why it matters**: re-recording the same combination saves the same `searchHotkey`, so `hotkey_changed` is false and nothing re-registers; the row stays "In use by another app" until the user picks another key and switches back, or relaunches. The sync logic (diff against last applied, unregister old, skip emit when unchanged) needs an `AppHandle`, so `## Protected` can't reach it.
- **Suggested change**: move the diffing into `Applied::follow(settings, os: &mut impl AlwaysOnOs)` with a plugin adapter and a recording test adapter; retry registration when the status is `refused`. Decide the retry rule first (retry on every Settings save, or only on a hotkey write).
- **Resolved** in be720a6: `Applied::follow(settings, os: &mut impl AlwaysOnOs)`; a `refused` hotkey is retried on every Settings save (the event carries no changed fields); tested with a recording adapter.

## Clean lenses
- slop-defender: no findings. Checked: the full diff of always_on/, window_view/, menu.rs, settings/, lib.rs, bridge.rs, src/core/always-on.ts, src/shell/{shell,settings-panel,hotkey}, src/search/search-panel.tsx and tests; every test maps to a `## Protected` UC.
- reusability-inspector: two findings, both applied. Checked: blocking.rs, menu.rs, lifecycle.rs, open_paths, integrations.ts, settings-panel.tsx, window-popover.tsx; greps for `off_main`, `spawn_blocking`, `is_focused`, `ActivationPolicy`, `Option<Option`.
- cleaner-architecture: two findings above. Checked: the seams always-on and window-view, Placement, prior reviews, the full diff.

## Checked, dropped
- [cleaner-architecture] `MenuAction` now carries both app-menu items and requests to a Window (`window_view` imports `menu`) — Placement extends `MenuRequested`; `tray:` ids kept apart, tested
- [cleaner-architecture] `menuRequest` stored instead of emitted — named decision: an event to a Window that just opened is lost
- [cleaner-architecture, slop-defender] `toggle_search` one-line wrapper — names the action at two call sites
- [cleaner-architecture] `window_view::request` pass-through to `change` — the seam's entry point
- [cleaner-architecture] `searchFieldFocused()` exported from the Search panel — the class stays private; covered by UC6
- [cleaner-architecture] Dock policy set in `refresh` — the only `set_activation_policy`, where Window count is known
- [slop-defender] `GLYPHS` aliases (`CMD`, `OPTION`, …) — `searchHotkey` may be hand-edited in the plugin's syntax
- [slop-defender] `hotkey_status`'s generic `register` closure, the `present` deserializer — the testability seam for UC1, the absent-vs-null rule for UC3
- [reusability-inspector] inline `tauri::Error` → `CoreError` in `app_hide` — repo-wide pattern
- [reusability-inspector] `last_or_first` beside `frontmost` — different fallbacks (last focused vs focused now)

## Architecture sync
Applied in place (check-docs green): always-on and window-view seams `settled` (both Checks print nothing; `tauri.conf.json` 0), in the seam index too; tech-stack `MenuRequested` line names the menu bar icon's actions as `menuRequest`; Constraints drops "one per stored view at launch" (a `--login` launch opens none); `CONTEXT.md` gains **Last used Window** and **Menu bar icon**.

Resolves earlier open items: open-from-cli's "always-on seam vs lost events" (requests go in the view as `menuRequest`, stamped `at`; `window_view::open` exported); window-views' "closing the last Window never quits is a target" (`on_run_event` prevents that exit).

Resolved ✅:
- **window-view seam Interface** misses `on_run_event` (Dock click / relaunch with no Window → `lastUsed`) and `focused(app)`; the doc is at 400/400, so adding them means cutting (proposed: the Followed paths sentence, the `window_view_set_search` line, part of **Files**) → `/update-architecture`. **Resolved** (docs/close-open-findings): `on_run_event` in Invariants, `focused(app)` beside `window_focus`; cut the title invariant and the newcomers sentence (in CONTEXT.md).
- **tech-stack Run events**: `ExitRequested` (last close prevented) and `Reopen` → `reach(lastUsed)` are not listed; at 1499/1500, needs cuts elsewhere (proposed: Stack › Core parenthetical, Geist family names, `GitStatusChanged` parenthetical) → `/update-architecture`. **Resolved** (docs/close-open-findings): a **Run events** line replaces Opened paths (links ADR-0002); cut the Geist names, the `GitStatusChanged` parenthetical and four other short phrases.
- ✅ **Domain term for the login launch**: **Launch at login** in CONTEXT.md, UI copy, `LaunchAtLoginStatus`, `AlwaysOn.launchAtLogin`, `Launch::AtLogin` and the seam docs — be720a6.

## PR review
PR review: clean (PR #12) · seams 0 · rules 0 · security 0. Seam Checks for always-on, window-view and core-bridge print nothing; security ledger clean for every changed file (plugin IPC commands not granted in `capabilities/default.json`; `menuRequest` is `skip_deserializing`; `prevent_exit` only on `code: None`).

## Resolved after review ✅ (refactor/window-view-core)
- [cleaner-architecture] off-main rule: `window_view::reach` now queues and returns; one seam-owned thread runs the queue in order. `Reach::Ask(action)` replaces reach-then-`request`; the four `detach` call sites are gone — e26f499
- PR review (#19): clean — seams 0 · rules 0 · security 0
