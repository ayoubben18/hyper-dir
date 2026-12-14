# Post-Implementation Review: Window views
**Reviewed**: 2026-12-13   **Scope**: missions 1–2 + protect / commits 234c960..1f67d2b

## Applied — safe fixes ✅ (commit d0faf4f)
- [slop-defender, reusability-inspector] deleted `Shown.worktrees`: computed on every render, never read (`drawnTabs` derives the set it uses) — src/shell/shown.ts
- [reusability-inspector] one test fixture `Registry::of(&[(project, worktrees)])` (first Worktree Main) replaces three copies of the Worktree JSON — src-tauri/src/registry/project.rs, window_view/{visibility,view}.rs, worktree_files/confine.rs

## Open — need your judgment ⬜
- none left; see Resolved below

## Clean lenses
- slop-defender: no further findings. Checked: full diff of window_view/, menu.rs, bridge.rs, lib.rs, src/shell, src/files, src/git, src/reader, src/core; every test maps to a `## Protected` UC.
- reusability-inspector: no further findings. Checked: full diff, plus greps for `is_focused`, not-registered messages, Worktree fixtures, `pointerdown`/`Escape`, `.worktrees` readers.
- cleaner-architecture: one finding above. Checked: seams window-view and core-bridge, window_view/{lifecycle,mod,view,visibility}.rs, worktree_files/confine.rs, src/shell, src/files, src/reader, src/git, src/core.

## Checked, dropped
- [cleaner-architecture] `Visibility` / `Showing` — deep: small interface, hides the last-Worktree, newcomer and adopt rules, tested
- [cleaner-architecture] close rule inline in `on_window_event` (`webview_windows().len() > 1`) — one comparison on runtime state only `lifecycle` owns
- [cleaner-architecture] `WindowViews::{remove, labels, insert}` — thin, but guard the private map across the module boundary
- [cleaner-architecture] adding a Project is two commands (`registry_add`, then `window_view_adopt`) — the bridge forbids `registry` calling `window_view`; adopt failing after add is a named shortcut
- [cleaner-architecture, slop-defender] `lifecycle::refresh` on every `change` — performance, named shortcut, unmeasured
- [cleaner-architecture, slop-defender] `WINDOW_BUTTON` data attribute shared by rail and popover — local press-outside idiom
- [slop-defender] `Opening::Folder` has no caller yet — the seam names it for open-from-cli
- [slop-defender] let-else guards in `Visibility::{hide, show}` — keep the pure module total for `adopt` / `forget_gone`
- [slop-defender] `window_focus` / `windows_get` return `CoreResult` but never fail — match the bridge's typed commands
- [reusability-inspector] focused-Window lookup in `menu.rs` and `lifecycle::cascaded` — two plain Tauri calls
- [reusability-inspector] inline `--pc` style in window-popover.tsx vs `identityStyle` — different parameter type, one line
- [reusability-inspector] `tick` set toggle in add-project.tsx and window-popover.tsx — four lines
- [reusability-inspector] Hide/Show button markup in files-panel.tsx and projects-panel.tsx — variants differ on purpose (prototype)
- [reusability-inspector] `shownIn` (UI) vs `Visibility::shown` (core) — the UI only joins the resolved `shown` with the Registry

## Architecture sync
Applied in place (`docs(window-views): sync architecture docs`): Window view seam Interface rewritten to the built shape (one view per Window, what it holds, `window_view_get` / `WindowViewChanged` to that Window only, Followed paths; `window_open` returns a label; `file(worktree, path)`), Files line names `mod.rs`, `view.rs`, `visibility.rs`, `lifecycle.rs`; Status `introducing` → `settled` (Check prints nothing; `tauri.conf.json` counts 0). This resolves file-reader's open item "Window view seam doc omits the per-Window view". Entry Points and Constraints in tech-stack were already current.

### ✅ [needs-judgment] The seam's "closing the last Window never quits" is a target, not today's behaviour
- **Doc**: docs/seams/window-view.md `Invariants:` (at its 400-word budget)
- **What**: the code still quits when the last Window closes (task constraint "until always-on"); tech-stack Constraints says so correctly. Either keep the line as the target always-on must meet, or reword to "keeps its view and quits for now; always-on stops that quit" → `/update-architecture`.
- **Resolved** by always-on (PR #12): `window_view::on_run_event` prevents that exit, so the line is true; the seam now names `on_run_event`.

### ✅ [needs-judgment] CONTEXT.md does not say closing a Window forgets its view
- **Doc**: CONTEXT.md § Relationships (830/2000 words)
- **What**: a user close drops that Window's view unless it is the last; a quit keeps every view. Suggested: extend "Each **Window** has exactly one **Window view**…" with "Closing a **Window** forgets its view, unless it is the last; quitting keeps every view." → `/domain-model`.
- **Resolved** (docs/close-open-findings): the suggested sentence, in Relationships.

## PR review
PR #8 · seams 1 · rules 4 · security 0. Worst per axis: seams — the seam doc showed unbuilt `reach` / `Launch` as settled; rules — `WindowView::title` matched on `Showing`'s variants outside `visibility.rs`; security — clean.

Applied ✅ (`refactor(window-views): PR review fixes`):
- [seams] Window view Status `settled; reach, Launch introducing` (index line too); `windows_get` named beside `WindowsChanged` — docs/seams/window-view.md, docs/seams/index.md
- [rules] `Visibility::hides_no_project()` replaces the `Showing` match in `WindowView::title` — window_view/{visibility,view}.rs
- [rules] removed a test comment naming a parameter `before()` does not have — window_view/visibility.rs
- [rules] boolean `registry(linked, api)` test helper replaced by named fixtures `app`, `app_and_api`, `app_with_feat`, `app_with_feat_and_api` — window_view/view.rs

Security: clean. Capability `"windows": ["*"]` adds no risk (every Window loads the bundled app under `default-src 'self'`); `window_open`, hide, show and adopt check every path against the Registry, `file` / `folder` through `confine`; labels are made in the core.

## Resolved after review ✅ (refactor/window-view-core)
- [cleaner-architecture] what a new Window shows: already pure since open-from-cli (`reach::Target::of(&Registry, Opening)`, one snapshot, `seed`); now tested in-process (refusals, folder landing, file as kept Tab) — e06c1b4
- [reusability-inspector] "not registered": one `registered_project` / `registered_owner(&Registry, path)` pair, used by `Target`, `window_view_expand_project`, `window_view_adopt` and `registered_in` — e06c1b4
- [rules] Hide / Show failure labels: one `useVisibility()` hook (`src/shell/shown.ts`) gives both panels hide, show and the label — 283fe3f
- PR review (#19): clean — seams 0 · rules 0 · security 0
