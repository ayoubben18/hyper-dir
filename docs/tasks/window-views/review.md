# Post-Implementation Review: Window views
**Reviewed**: 2026-12-13   **Scope**: missions 1–2 + protect / commits 234c960..1f67d2b

## Applied — safe fixes ✅ (commit d0faf4f)
- [slop-defender, reusability-inspector] deleted `Shown.worktrees`: computed on every render, never read (`drawnTabs` derives the set it uses) — src/shell/shown.ts
- [reusability-inspector] one test fixture `Registry::of(&[(project, worktrees)])` (first Worktree Main) replaces three copies of the Worktree JSON — src-tauri/src/registry/project.rs, window_view/{visibility,view}.rs, worktree_files/confine.rs

## Open — need your judgment ⬜
### [cleaner-architecture] What a new Window shows is decided in `lifecycle.rs`, behind an `AppHandle`
- **Files**: src-tauri/src/window_view/lifecycle.rs (`seeded`, `Opening`), window_view/mod.rs (`registered`), worktree_files/confine.rs (`confine` / `within`)
- **Why it matters**: `seeded` holds Window view rules (visibility per Opening, a `folder` Opening expanding its ancestors, a `file` Opening as a kept Tab, an empty `group` refused) that need no Window, yet take an `AppHandle`, so none of them is tested (`## Protected` covers only the `Visibility` constructors). It also reads the Registry three times per Opening, and builds a `Hideable::Project` only to check registration.
- **Suggested change**: `lifecycle::open` confines `file` / `folder` paths against the one Registry snapshot; a pure `WindowView::opening(opening, confined, &Registry) -> CoreResult<WindowView>` in `view.rs` seeds visibility, folders and the kept Tab, tested in-process. Optionally expose `within` with a Registry snapshot (a worktree-files seam change).

### [reusability-inspector] The "not registered" check is still written inline beside its new helper
- **Files**: src-tauri/src/window_view/lifecycle.rs (`seeded`, `Opening::Worktree` arm), window_view/mod.rs (`window_view_expand_project`), helpers `registered` / `not_registered` in mod.rs
- **Why it matters**: the same check and message live in three places in `window_view` (plus `confine.rs`); `seeded` re-reads the Registry through `registered(app, …)` while holding a snapshot, so one Opening can be checked against two snapshots.
- **Suggested change**: let the helper take `&Registry` and return the match (`registered_project`, `registered_owner`), and call it from `seeded`, `window_view_adopt` and `window_view_expand_project`. Changes the helper's signature; pairs with the finding above.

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

### ⬜ [needs-judgment] The seam's "closing the last Window never quits" is a target, not today's behaviour
- **Doc**: docs/seams/window-view.md `Invariants:` (at its 400-word budget)
- **What**: the code still quits when the last Window closes (task constraint "until always-on"); tech-stack Constraints says so correctly. Either keep the line as the target always-on must meet, or reword to "keeps its view and quits for now; always-on stops that quit" → `/update-architecture`.

### ⬜ [needs-judgment] CONTEXT.md does not say closing a Window forgets its view
- **Doc**: CONTEXT.md § Relationships (830/2000 words)
- **What**: a user close drops that Window's view unless it is the last; a quit keeps every view. Suggested: extend "Each **Window** has exactly one **Window view**…" with "Closing a **Window** forgets its view, unless it is the last; quitting keeps every view." → `/domain-model`.

## PR review
PR #8 · seams 1 · rules 4 · security 0. Worst per axis: seams — the seam doc showed unbuilt `reach` / `Launch` as settled; rules — `WindowView::title` matched on `Showing`'s variants outside `visibility.rs`; security — clean.

Applied ✅ (`refactor(window-views): PR review fixes`):
- [seams] Window view Status `settled; reach, Launch introducing` (index line too); `windows_get` named beside `WindowsChanged` — docs/seams/window-view.md, docs/seams/index.md
- [rules] `Visibility::hides_no_project()` replaces the `Showing` match in `WindowView::title` — window_view/{visibility,view}.rs
- [rules] removed a test comment naming a parameter `before()` does not have — window_view/visibility.rs
- [rules] boolean `registry(linked, api)` test helper replaced by named fixtures `app`, `app_and_api`, `app_with_feat`, `app_with_feat_and_api` — window_view/view.rs

### ⬜ [rules] Hide / Show failure labels written two ways
- **Files**: src/files/files-panel.tsx (`[command, "Not hidden"]` table), src/shell/projects-panel.tsx (`failure === hide.error ? "Not hidden" : "Not shown"`)
- **Why it matters**: one rule (failed command → label) in two shapes; a new visibility command or reworded label is edited twice.
- **Suggested change**: use one style in both panels, or leave it (two lines each).

Security: clean. Capability `"windows": ["*"]` adds no risk (every Window loads the bundled app under `default-src 'self'`); `window_open`, hide, show and adopt check every path against the Registry, `file` / `folder` through `confine`; labels are made in the core.
