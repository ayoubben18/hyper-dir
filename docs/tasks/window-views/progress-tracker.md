# Task: Window views

**Status**: Validated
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
- [ ] Mission 1: Hide and show in a Window view — verify: build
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
_Filled in as each mission completes._

## Protected
_Filled in by the protect step after the last mission._
