# Task: Window views

**Status**: In dev
**Type**: Full-stack
**Created**: 2026-12-13
**Roadmap**: mac-daily-driver (depends on file-reader)

## Problem
The app has one Window and it shows every registered Project. The user can't keep one Window on one Project, can't open a second Window, and can't hide a Project or Worktree they don't read.

## Outcome
The user opens Windows for everything, a Project, a Worktree, a file or a group of Projects. They hide and show Projects and Worktrees per Window. After a quit, every open Window comes back with its own Window view, size and position.

## Constraints / Notes
- Visibility per Window view: projects and worktrees are each `all { hidden }` or `only { shown }`. Openings: Everything → both `all`; This project / group → projects `only`, worktrees `all`; This worktree / This file → both `only`. A newcomer (a Project registered or a Worktree detected later) shows under `all` and stays hidden under `only`. A Project added from a Window is shown in that Window; unticked Worktrees in the add card start hidden there.
- Hiding: Tabs of hidden things stay stored, undrawn, and come back on Show. A Split showing one closes, or empties when it is the only Split. Hiding the last shown Worktree hides the Project. The Git panel lets go of a hidden Worktree. Hidden Projects leave the rail, the tree, the Projects panel's shown state and the Changes overview; cross-project-search filters through the same `shown` set.
- Watching and git status keep running for every registered Worktree; hiding changes only what a Window shows.
- New Window: File › New Window ⌘N and the rail Window button open the prototype popover (Everything, This project, This worktree, This file, A group of projects; then Open windows, a click focuses one). This file opens a kept Tab. New Windows cascade from the focused one.
- Lifecycle: quit restores every open Window; a user close drops its view; the last Window closed comes back next launch (closing it still quits until always-on). Close Window moves to ⌘⇧W (⌘W is file-reader's Close Tab).
- Native title names what the Window shows: a Project name, `web, api-server`, or `All projects`. The macOS Window menu lists them.
- Capability `default.json` covers every Window (`"windows": ["*"]`).
- git-status is planned before this task but may land after it; its tracker carries a note to filter through `shown`.
- Outside the blast radius: none.

## Architecture
Reshape of the Window, fit for visibility. Today the one Window is declared in `tauri.conf.json` and Tauri creates it; nothing in the core knows Windows exist beyond a label. Target: `window_view` (file-reader) owns both the view and the native Window, so the stored view list is the Window list:

```
menu ⌘N / popover ──window_open(opening)──▶ window_view ── lifecycle.rs: create · restore at launch · close drops view
                                              │ visibility { all{hidden} | only{shown} } × Registry ──▶ shown
UI rail · tree · Projects panel · tabs ◀── windowView.shown          WindowsChanged ──▶ popover "Open windows"
```
Why: two modules (a `windows` module plus `window_view`) would keep the same label list in lockstep. Unlocks: open-from-cli and always-on open Windows through `window_view::open`; cross-project-search reads `shown`.

## Placement
- Window lifecycle → introduce `src-tauri/src/window_view/lifecycle.rs` inside file-reader's `window_view` (seam `docs/seams/window-view.md`, option "window_view owns the Window", picked 2026-12-13); static Window removed from `tauri.conf.json`
- visibility, `shown`, hide/show → extend `window_view` (Store shape, commands, reacts to `RegistryChanged` as file-reader planned)
- open-windows list → extend the Core bridge: one more app-wide resource (`windows`, `WindowsChanged`) of the documented shape
- New Window / Close Window menu items → extend `src-tauri/src/menu.rs`; `NewWindowRequested` emitted to the focused Window
- frame restore per Window → reuse `tauri-plugin-window-state` (keys by label)
- hide/show UI → extend `src/files/` (file-reader) tree, `src/shell/projects-panel.tsx`, `src/shell/add-project.tsx`, `src/shell/rail.tsx`
- Window popover → introduce `src/shell/window-popover.tsx` from the prototype's `.pop` markup
- No new packages; adopt-or-build not run (window creation and frame restore are Tauri's).

## UI Spec
Reference: `docs/prototypes/rail-git.html` (user-supplied; prototype-ui skipped). Files tree: Project header Hide button (`root-h`), hidden Worktree row "<name> is hidden" + Show (`.hid-wt`), collapsed "Hidden projects (n)" section with Show (`.hid`, `.hid-r`). Projects panel: Hide/Show per Project and per Worktree when it has more than one (`.pm-h`, `.pm-w.off`), count "n hidden". Add card: Worktree checkboxes, "Untick one to add it hidden". Window popover (`.pop`, `.pop-o`, `.grp`, `.win-row`) next to the rail Window button, badge with the Window count when more than one.

## Missions
- [x] Mission 1: Hide and show in a Window view — verify: build
  - `window_view`: visibility `{ projects, worktrees }` each `all { hidden } | only { shown }` (the `main` view loads as both `all`); resolved `shown` in the view payload, recomputed on `RegistryChanged`; `window_view_hide(target)`, `window_view_show(target)` for a Project or Worktree; last shown Worktree hides the Project; Splits showing hidden Tabs close or empty; Git panel Worktree cleared when hidden (if git-status has landed)
  - `window_view_adopt(project, hiddenWorktrees)` after `registry_add`: shows the Project here, hides the unticked Worktrees
  - UI: rail avatars, Files tree, Tabs and (if landed) Changes overview and Git panel filter through `shown`; tree Hide on Project headers, hidden Worktree rows, "Hidden projects (n)"; Projects panel Hide/Show and count; add card checkboxes
  - `bridge.rs`, `pnpm bindings`
- [ ] Mission 2: Many Windows, restored on relaunch — verify: build
  - `window_view/lifecycle.rs`: Window removed from `tauri.conf.json`; `setup` opens one Window per stored view (label = key) or one `everything`; new labels `w<n>`, cascaded from the focused Window; `CloseRequested` drops the view unless it is the last Window; confirm a quit sends no `CloseRequested` and every view survives; frame restored per label
  - `window_open(opening)` seeding visibility per opening (This file: kept Tab of the target); native title kept current; `windows` resource + `WindowsChanged`; `window_focus(label)`
  - `capabilities/default.json` `"windows": ["*"]`
  - menu: File › New Window ⌘N → `NewWindowRequested` to the focused Window; custom Close Window ⌘⇧W replaces the predefined one
  - UI: Window popover (`src/shell/window-popover.tsx`) on the rail button and ⌘N, Open windows list focuses on click, rail badge
  - tech-stack: commands, events, capability, "Closing the Window quits" constraint; seam doc Check confirmed

## Mission Summaries
### Mission 1: Hide and show in a Window view
- **Files**: `src-tauri/src/window_view/visibility.rs` (new), `window_view/{mod,view}.rs`, `bridge.rs`, `src/core/{bindings,index,window-view}.ts`; `src/shell/shown.ts` (new), `src/shell/{rail,projects-panel,add-project,worktree-row,shell,icons}.tsx`, `projects.css`; `src/files/{files-panel.tsx,rows.ts,files.css}`; `src/reader/{labels.ts,tabs,split,reader}.tsx`; `src/git/{changes-overview,git-panel}.tsx`; tests `src/git/changes-overview.test.tsx`, `src/reader/markdown/markdown-view.test.tsx`, `src/shell/projects-panel.test.tsx`; `docs/architecture/tech-stack.md`, `docs/seams/window-view.md`, `docs/tasks/git-status/review.md`
- **Built**: `Visibility { projects, worktrees }`, each `Showing` = `{ kind: "all", hidden }` · `{ kind: "only", shown }` (default both `all`; serde defaults keep old `window-views.json` loading). `Visibility::{shown(registry) -> Vec<ShownProject { path, worktrees }>, hide, show, adopt, forget_gone}`: a Project shows only with a shown Worktree; hiding the last shown Worktree hides the Project and un-hides that Worktree (Show brings it back); showing a Project none of whose Worktrees shows shows all of them; showing a Worktree shows its Project. `WindowView` gains `visibility` and `shown`; `WindowView::resolve(registry)` recomputes `shown`, closes Splits showing Tabs outside it (empties the only one) and resolves `git.worktree` (picked while shown, else the focused Tab's). Every change, every read (`current_view`) and `WindowViews::follow_registry(registry, open)` (replaces `drop_removed`/`holds_any`/`forget`; also reconciles at setup) resolve; a view whose resolution changed gets a new revision and its `WindowViewChanged`. Commands: `window_view_hide(target)`, `window_view_show(target)` (`Hideable` = `{ kind: project | worktree, path }`), `window_view_adopt(project, hiddenWorktrees)`; targets validated by `registered()` (`notRegistered`), which `window_view_git` now reuses. UI: `useShown()` / `shownIn(registry, view)` → `{ registry, view, projects (shown Worktrees only), hiddenProjects, hiddenWorktrees, worktrees }`; `drawnTabs(view)` for Tabs, the Split chooser and ⌃Tab. Rail, tree, Changes overview, Git panel read `useShown`; tree Hide on Project headers (`.root-h`), `.hid-wt` rows with Show, collapsed "Hidden projects (n)" (`.hid-h`, `.hid-r`); Projects panel Hide/Show per Project and per Worktree (>1, Project shown), "n hidden"; add card checkboxes feed `window_view_adopt` after `registry_add`.
- **Verified**: `build` — `pnpm typecheck`, `pnpm lint`, `pnpm build`, `pnpm test` (25 passed); `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test` (61 passed, bindings current); core-bridge Check prints nothing, window-view Check unchanged (`tauri.conf.json` still counts 1 until Mission 2); `check-docs` 0 failing. A throwaway test (removed) walked hide/show/adopt under `all` and `only` and the `Hideable` JSON shape. Edited tests: the three `WindowViews` tests in `view.rs` (registry argument; the old-file test now also strips `visibility`/`shown` and expects the Git panel resolved to the focused Tab; the Git-panel test expects both views changed since both showed the gone Worktree); payload fixtures in `changes-overview.test.tsx` and `markdown-view.test.tsx`; `projects-panel.test.tsx` seeds `windowViewGet` and asserts `windowViewAdopt("/code/app", ["/code/app-hotfix"])`.
- **Not verified**: the GUI app (hide/show rendering, Split closing, events on registry changes).
- **Integrates with**: Mission 2 — `window_open(opening)` seeds a new view's `Visibility` directly (`Showing::Only { shown }` per opening) inside `WindowViews::change`, which resolves it; `follow_registry(registry, open)` already takes the open Window labels (`app.webview_windows()`), so lifecycle only adds/drops stored views. The native title reads `shown`.
- **Shortcuts**: `shown` is persisted with the view (it is what the Window was last told; resolved again on every read). Gone paths are pruned from `visibility`, so a Worktree removed and re-created comes back as a newcomer. A hidden Project's Worktrees show struck through in the Projects panel without per-Worktree buttons (the payload carries no per-Worktree state for hidden Projects). If `window_view_adopt` fails after `registry_add`, the add card closes anyway (the Project is registered; the view's own rule decides). Tabs of a Worktree that left the Registry (Project kept) stay stored and undrawn.

## Protected
_Filled in by the protect step after the last mission._
