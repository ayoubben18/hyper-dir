# Task: Sidebar drill-down and project Groups

**Status**: Completed — PR #30
**Type**: Full-stack
**Created**: 2026-12-14

## Problem
The Files panel shows every Project at once, each Worktree expandable into its full tree, in one long scroll. With several Projects and many Worktrees it becomes a wall. Projects also have no way to be organised: the user wants to file related ones (the Talentino Projects, personal, other work) together.

## Outcome
The Files panel shows one level at a time: Projects (under their Groups), then a Project's Worktrees, then one Worktree's file tree, with a breadcrumb, Back and Forward, switching to a sibling Worktree, pinned and recent Worktrees and a filter. In the rail, a Group is a folder button that opens and closes to show its Projects, Discord style. Groups are made, renamed, emptied and reordered by dragging in the rail or from the Projects panel.

## Constraints / Notes
- **Group**: a named, ordered set of Projects in the Registry, shared by every Window. A Project is in at most one Group; ungrouped ones sit between Groups at the top level. A Group is never empty: moving out its last Project deletes it, and deleting a Group ungroups its Projects.
- Order is the user's: Projects and Groups are dragged in the rail to reorder, and every list (rail, Files, Changes overview, Spotlight, Projects panel) follows the Registry order. A Group's Projects stay together in that order.
- Making a Group: drop one Project avatar onto another (it is named "New group" and opens for renaming), or **New group** in the Projects panel with at least one Project picked.
- Per Window, kept in the Window view and restored on relaunch: which Groups are open, where the Files panel is (Projects, a Project, a Worktree), its pinned and recent Worktrees (recents capped at 8). Back and Forward history is not kept.
- The window option "A group of projects" (`Opening::Group`) becomes `Opening::Projects`, labelled "Chosen projects", so "Group" means one thing.
- Shortcuts, all free today: ⌘[ / ⌘] Back and Forward (Backspace too inside the panel), ⌘⇧E the Jump menu, ⌥1–⌥9 pinned then recent Worktrees, `/` the filter.
- A landing (`reach` on a folder or file, a rail avatar, a Spotlight result) moves the Files panel to that place.
- Outside the blast radius: none found.

## Architecture
Reshape. Today the Files panel is one flattened tree over every shown Project (`src/files/rows.ts` builds Projects → Worktrees → entries), and its only state is `ExpandedProject { open, folders }` per Project. The Registry is a flat list in registration order.

Target:
- **Registry** gains user order and Groups: `projects` in user order, `groups: [{ id, name }]`, `Project.group?: id`, with the contiguity and never-empty rules enforced in one place (`registry/groups.rs`) behind commands to make, rename, delete, move a Project (into a Group or between items) and move a Group.
- **Window view** gains `sidebar: { place: projects | project(path) | worktree(path), pins, recents, openGroups }` (`place`, since `at` already names a request stamp there). `ExpandedProject.open` goes, and the per-Worktree expanded folders stay. Old stored views and the old Registry load with defaults.
- **Files panel** becomes three levels driven by `sidebar.place`. The tree level is today's tree, scoped to one Worktree, so `rows.ts` shrinks to one Worktree's rows.
- **Rail** draws the Registry order with Group folders, and drags through one module.

Unlocks: Groups as a Search scope, and opening a Window over a Group.

## Critique
Plan critic (2026-12-14): accepted all three. `sidebar.at` became `place`, since `at` is a request stamp in the Window view. Mission 2 writes the seam doc first. Pinned and Recent worktrees are defined in CONTEXT.md.

## Placement
- user order, Groups and their rules → extend the Registry (`src-tauri/src/registry/`, new `groups.rs` for the pure rules; commands in `mod.rs`)
- `Opening::Group` → rename to `Opening::Projects` (`window_view/reach.rs`, `open_paths`, `window-popover.tsx`)
- sidebar place, pins, recents, open Groups → extend the Window view (`window_view/view.rs`, commands in `mod.rs`); landing sets the place in `reach.rs`
- drill-down levels, breadcrumb, Jump menu, filter → reshape `src/files/` (`files-panel.tsx` into level components; `rows.ts` scoped to one Worktree)
- Group folders in the rail → extend `src/shell/rail.tsx`
- rail dragging → build `src/shell/rail-drag.ts` on pointer events (see ## Adopt or Build)
- Group management → extend the Projects panel (`src/shell/projects-panel.tsx`)

## Adopt or Build
Checked 2026-12-14.

| Piece | Verdict | Library | Why |
| --- | --- | --- | --- |
| Rail drag: reorder, drop onto to make a Group, into and out of a Group | build | none | One vertical list of at most ~15 items with three drop zones (before, after, onto): about 150 lines on pointer events, which also avoids Tauri's drag-and-drop interception |
| ↳ | lost | @dnd-kit/core 6.3.1 + @dnd-kit/sortable 10.0.0 | fails Maintained: no release since Dec 2024; the repo's work moved to @dnd-kit/react |
| ↳ | lost | @dnd-kit/react 0.5.4 | healthy (released 2026-12-12, 3.4M/week, React 19, ESM + types, no advisories) but pre-1.0 API, too heavy for one list |
| ↳ | lost | @atlaskit/pragmatic-drag-and-drop 4.0.1 | healthy (4.0M/week) but HTML5 drag events, which Tauri's drag-drop handling can intercept; no built-in drop-onto |

## UI Spec
Picked **Drill-down** from the sidebar prototypes (`.prototypes/sidebar-navigation/drill-down.html`, local only): one level at a time with slide transitions under 300ms, a header with Back and Forward and a Jump button, and a breadcrumb `Projects › hub › main`. The Projects level adds Group section headings that fold (the same open state as the rail). The Worktrees level shows branch, path, ahead/behind and change count. The tree level has a Switch worktree menu, a Pin toggle and a `/` filter.
Rail: a Group is one button showing up to four mini avatars (2×2) and its name. Clicking it opens it, and its Project avatars appear under it inside a tinted rounded frame, Discord style. Dragging shows a line between items, or a highlight when dropping onto an item.
Projects panel: a **New group** button, and on each Group a heading with Rename and Delete group. Each Project card has a **Group** picker.

## Missions
- [x] Mission 1: Groups and user order in the Registry — verify: build
  - `Registry.groups`, `Project.group`, user order; `registry/groups.rs` enforces contiguity, never-empty and ungroup-on-delete
  - commands `registry_group_create(name, projects)`, `registry_group_rename(id, name)`, `registry_group_delete(id)`, `registry_move_project(project, group?, before?)`, `registry_move_group(id, before?)`; an old Registry file loads ungrouped in its current order
  - rename `Opening::Group` → `Opening::Projects` and its UI copy; add **Group**, **Pinned worktree** and **Recent worktrees** to CONTEXT.md, extend the **Window view** definition with the Files panel's place, pins, recents and open Groups, and update the moved lines to the seam and tech-stack docs
- [x] Mission 2: The Files panel's place in the Window view — verify: build
  - first, write the sidebar interface into `docs/seams/window-view.md` (field shape, the three commands, a landing sets the place, recents capped at 8, defaults for old views)
  - `WindowView.sidebar { place, pins, recents, openGroups }`, drop `ExpandedProject.open`; commands `window_view_go(place)`, `window_view_pin(worktree, on)`, `window_view_open_group(id, open)`; going to a Worktree records it in recents
  - `reach` landings and the rail avatar set `place`; old stored views load at Projects
- [x] Mission 3: Drill-down Files panel — verify: build
  - Projects level under Group sections (folding) plus Hidden projects; Worktrees level; tree level scoped to one Worktree (`rows.ts` reshaped)
  - header: Back and Forward (⌘[ ⌘], Backspace), breadcrumb, Switch worktree, Pin, Jump menu (⌘⇧E) with ⌥1–⌥9, `/` filter; slide transitions with reduced motion honoured
- [x] Mission 4: Group folders in the rail, dragging and Group management — verify: build
  - rail draws the Registry order with Group folder buttons that open and close (`openGroups`)
  - `rail-drag.ts`: drag to reorder Projects and Groups, drop onto a Project to make a Group, drag into and out of a Group
  - Projects panel: New group, Rename, Delete group, Group picker per Project

## Mission Summaries
### Mission 1: Groups and user order in the Registry
- **Files**: `src-tauri/src/registry/groups.rs` (new), `registry/mod.rs`, `registry/project.rs`, `error.rs`, `bridge.rs`, `window_view/reach.rs`, `open_paths/mod.rs`, `src/core/bindings.ts`, `src/core/registry.ts`, `src/core/index.ts`, `src/shell/window-popover.tsx`, `CONTEXT.md`, `docs/seams/window-view.md`, `docs/architecture/tech-stack.md`, seven UI test fixtures
- **Built**: `Registry.groups: Group[]` (`{ id, name }`), `Project.group: number | null`, `projects` in the user's order. `groups.rs` keeps the rules (at most one Group, contiguous, never empty) through one `place` primitive; `remove` drops an emptied Group. Five commands, each saving, emitting `RegistryChanged` and returning the Registry. New `CoreErrorKind::EmptyName`; unknown Projects or Groups are `notRegistered`. `Opening::Group` is `Opening::Projects` (`kind: "projects"`), the popover says "Chosen projects"; the `group` icon stays (a 2×2 grid, which also suits Group folders).
- **Verified**: `build`. `cargo test` (160, 12 new in `groups.rs`), `cargo clippy --all-targets` (clean), `cargo fmt --check`, `pnpm typecheck`, `pnpm lint`, `pnpm test` (79), `check-docs.js` (0 failing), `pnpm bindings`.
- **Tests changed**: `reach.rs` and `open_paths` tests use `Opening::Projects` / `"projects"` (rename; `open_paths::grouped` is now `together`); `window-popover.test.tsx` expects `{ kind: "projects" }`; Registry fixtures in seven UI tests gained `groups: []` and `group: null`, which the types now require.
- **Integrates with**: commands `registryGroupCreate(name, projects)`, `registryGroupRename(id, name)`, `registryGroupDelete(id)`, `registryMoveProject(project, to: Destination)`, `registryMoveGroup(id, before: TopLevelEntry | null)`. From `../core`: `Group { id: number; name: string }`, `TopLevelEntry = { kind: "project"; path } | { kind: "group"; id }` (a grouped Project stands for its Group), `Destination = { kind: "topLevel"; before: TopLevelEntry | null } | { kind: "group"; id; before: string | null }` (`before` a Project of that Group). The top-level order is derived by walking `registry.projects` and starting a Group at its first Project; no helper exists yet (Mission 3/4 should add one in `src/core/registry.ts` or the shell, once).
- **Gotchas**: Group ids are never reused (`Registry.lastGroupId`, added by the parent after review), but Mission 2 should still drop `openGroups` ids the Registry no longer has. `registryGroupCreate` returns the Registry, not the id: find the new Group as the `group` of the first listed Project. New Projects still take the colour after the last Project in the list, which is now the user's order, not registration order.

### Mission 2: The Files panel's place in the Window view
- **Files**: `src-tauri/src/window_view/sidebar.rs` (new), `window_view/view.rs`, `window_view/mod.rs`, `window_view/reach.rs`, `registry/mod.rs` (exports `GroupId`), `bridge.rs`, `src/core/bindings.ts`, `src/core/window-view.ts`, `src/core/index.ts`, `src/files/rows.ts`, `src/files/files-panel.tsx`, `docs/seams/window-view.md`, `docs/architecture/tech-stack.md`, eight UI test fixtures
- **Built**: `WindowView.sidebar: Sidebar { place, pins, recents, openGroups }` in `sidebar.rs`, `Place` = `projects` · `project { path }` · `worktree { path }` (default `projects`). Going to a Worktree puts it first in `recents` (at most 8); a pinned Worktree is never in `recents` (pinning takes it out, going to it does not add it). `resolve` (every change and Registry change) drops pins and recents no longer in the Registry and `openGroups` the Registry no longer has, and sets a place the view does not show (hidden or gone) to `projects`; a hidden Worktree keeps its pin and recent. Landings set the place: `reach` and every Opening (`project` → project, `worktree` / `folder` / `file` → worktree, `everything` / `projects` → projects; `show` on an existing Window now always issues a change), and `window_view_open` with `where: "here"` goes to the file's Worktree (`beside` does not). `ExpandedProject` is gone: `WindowView.projects` became `expanded: { [project]: { [worktree]: folders[] } }`; `window_view_expand_project` is removed. The old `Place` (`here` · `beside`) is renamed `Where`; the `OpenTarget.where` field and its values are unchanged.
- **Verified**: `build`. `cargo test` (167, 3 new in `sidebar.rs`, 2 in `view.rs`, 1 in `reach.rs`), `cargo clippy --all-targets` (clean), `cargo fmt --check`, `pnpm typecheck`, `pnpm lint`, `pnpm test` (79), `check-docs.js` (0 failing), `pnpm bindings`.
- **Tests changed**: `view.rs` tests use `Where::Here` / `Where::Beside` (rename) and read `view.expanded` instead of `projects[..].folders`; the landing test lost "and the project row" from its name (no Project row to open), and the requests test checks the expanded Worktree row survives a reload instead of `open`. `reach.rs`'s folder-seed test reads `expanded[app][app]`. UI fixtures in eight tests swap `projects: {}` for `expanded: {}` plus a default `sidebar`, which the type now requires; `files-panel.test.tsx` uses the new `expanded` shape.
- **Integrates with**: commands `windowViewGo(place: Place)`, `windowViewPin(worktree: string, pinned: boolean)`, `windowViewOpenGroup(id: number, open: boolean)`, each returning the `WindowView`. From `../core`: `Sidebar { place: Place; pins: string[]; recents: string[]; openGroups: number[] }`, `Place = { kind: "projects" } | { kind: "project"; path } | { kind: "worktree"; path }`, `Where = "here" | "beside"`, `WindowView.expanded[project]?.[worktree]` (folders, `""` the Worktree's row). The rail avatar calls `windowViewGo({ kind: "project", path })`.
- **Gotchas**: `windowViewGo` never errors: a target the Window does not show lands at `projects`. `windowViewPin(…, true)` and `windowViewOpenGroup(…, true)` refuse unknown targets with `notRegistered`; unpinning and closing never do. Pins and recents may name hidden Worktrees, so the UI filters them by `shown` before listing or numbering them (⌥1–⌥9). Old stored views drop their expanded folders once (`projects` → `expanded` changed shape; no migration, UI state only). Interim tree: every non-missing Project row shows open and clicking it does nothing, until Mission 3 replaces the tree. `Place` now means the sidebar place everywhere; use `Where` for `here` / `beside`.

### Mission 3: Drill-down Files panel
- **Files**: `src/files/files-panel.tsx` (rewritten), `src/files/places.ts` (new), `src/files/level.tsx` (new), `src/files/list-levels.tsx` (new), `src/files/tree-level.tsx` (new), `src/files/menu.tsx` (new), `src/files/rows.ts`, `src/files/files.css`, `src/core/registry.ts`, `src/core/index.ts`, `src/shell/shell.tsx`, `src/shell/panels.tsx`, `src/shell/navigation.ts`, `src/shell/icons.tsx`, two tests
- **Built**: the Files panel draws one level from `view.sidebar.place`, never local state: **Projects** (ungrouped Projects and Group headings in Registry order; a heading folds through `windowViewOpenGroup`, a filter opens every Group; Project rows with avatar, Worktree count, change pill, Folder missing, Hide on hover; the Hidden projects section with Show), **Worktrees** (`BranchName`, `WorktreeBadges`, a pin mark, ahead/behind, change pill, path; hidden Worktrees with Show), **tree** (today's tree for one Worktree, plus Switch worktree, Pin and the filter in its header). Header: Back and Forward (⌘[ ⌘], Backspace inside the panel outside a field), a breadcrumb whose crumbs go there, Jump (⌘⇧E) listing shown Pinned then Recent worktrees with ⌥1–⌥9, and a `/` filter per level (Escape clears it, ↓ or Enter steps into the list). Levels slide in from the right going deeper or Forward and from the left going up or Back (200ms, transform and opacity, off under reduced motion); a level that the panel opens on does not slide. Going to a Worktree from the panel also picks it for the Git panel, as the old Worktree row did. The rail avatar calls `windowViewGo({ kind: "project" })` and shows Files. `rows.ts` builds one Worktree's rows (`entry` and `note` only) and filters them by name, each match under its folders. `topLevel(projects, groups)` in `src/core/registry.ts` walks Projects into top-level items.
- **Verified**: `build`. `pnpm typecheck`, `pnpm lint` (clean), `pnpm test` (84), `pnpm build`, the theme-tokens Check (only its documented exceptions). No Rust changed.
- **Tests changed**: `files-panel.test.tsx` rewritten for the levels: the old flat-tree test became the Projects level (Hide, Hidden projects, going into a Project) and the Worktrees level (hidden Worktree with Show, going into one picks it for Git); new tests for Group folding, Back/Forward and the breadcrumb, the Jump menu and ⌥ digits, and the `/` filter; the two tree key tests now start at the tree level with `expanded` without `""`. `navigation.test.ts` reveals a folder, since `Reveal` is now `{ worktree, folder }` only (the Project reveal became a place).
- **Integrates with**: `topLevel(projects, groups): TopLevelItem[]` and `TopLevelItem = { kind: "project"; project } | { kind: "group"; group; projects }` from `../core`, for the rail's Group folders and the Projects panel. `openGroups` is the fold state shared with the rail (`windowViewOpenGroup(id, open)`). `usePlaces(place)` lives in the Shell (so history survives switching panels) and its `places.go(place)` is how the rail moves the panel. The rail is untouched apart from that: Group folders, `aria-current` on the avatar of the current Project and dragging are Mission 4.
- **Gotchas**: Back and Forward history follows every place change, whoever caused it (panel, rail, landing); a Back that lands elsewhere (target hidden) counts as a plain move. `Reveal` lost its `project` kind; a landing on `""` reveals nothing but marks the reveal done. The Hide button on a Project row is invisible until hover on pointer devices (still focusable). The Worktrees filter matches branch names only (paths share a prefix). The tree filter matches only loaded rows (open folders), as specified.

### Mission 4: Group folders in the rail, dragging and Group management
- **Files**: `src/shell/rail-drag.ts` (new), `src/shell/rail-drag.test.ts` (new), `src/shell/rail.tsx`, `src/shell/projects-panel.tsx`, `src/shell/navigation.ts`, `src/shell/panels.tsx`, `src/shell/shell.tsx`, `src/shell/icons.tsx` (`edit`), `src/shell/shell.css`, `src/shell/projects.css`, three tests
- **Built**: the rail draws `topLevel(shown projects, groups)`. A Group is one `.rb.rg` button: closed, a 2×2 grid of up to four `.av.sm`; open, a folder glyph, with its Projects under it in a tinted rounded frame (`.rail-group.open`). It toggles `windowViewOpenGroup` (the Files panel's fold state), says `<name>, group of N projects[, M changed]` and carries the Changes-style badge. The Project avatar of the Files panel's place gets `aria-current` and a ring. `rail-drag.ts`: the pure `dropTarget(dragged, slots, y)` turns a pointer height into a `Drop` (`makeGroup` · `moveProject(Destination)` · `moveGroup(before)`) plus a mark (a line, `inset` inside an open Group, or a ring), null when nothing would change; `useRailDrag` wires pointer events on `window` (4px threshold, ghost and line drawn `position: fixed`, Escape cancels, the click a drag ends on is swallowed). The middle half of an ungrouped Project or another Group's folder is "onto"; after an open Group's last Project is inside it, below the last entry is the top level's end. A Project dropped onto a Project makes "New group" (target first, so the Group stands where the target was), opens it and shows the Projects panel renaming it: **renaming lives in the Projects panel** (the rail is 68px wide), through a new `Navigation.renaming` / `navigate.renameGroup(id)`. Projects panel: ordered by `topLevel` over every registered Project; **New group** (inline card: name, checklist, Make group); a section per Group with heading (Rename inline, Enter saves, Escape cancels; Delete group with a confirm saying its Projects stay ungrouped); each Project card has a **Group** select ("No group" leaves the Group and stands right after it) and, like each Group heading, **Move up** / **Move down** (disabled at the ends, within the Group or the top level).
- **Verified**: `build`. `pnpm typecheck`, `pnpm lint` (clean), `pnpm test` (99), `pnpm build`, `check-docs.js` (0 failing), the theme-tokens Check (only its documented exceptions). No Rust changed.
- **Tests changed**: `rail.test.tsx` renders through a helper that passes the new `onGroupMade`; new tests for the folder order and open/close, a drop onto a Project making a Group (rects stubbed), and Escape cancelling. `projects-panel.test.tsx` passes `renaming`; new tests for the Group order, New group, Rename and Delete group, the rename-on-arrival field, the Group picker and Move up/down. `navigation.test.ts` expects `renaming: null` on the Projects navigation (new field). New `rail-drag.test.ts` covers `dropTarget`.
- **Integrates with**: `dropTarget`, `RailEntry`, `Drop` and `useRailDrag` in `src/shell/rail-drag.ts`; `Rail`'s new prop `onGroupMade(id)`; `ProjectsPanel`'s `renaming`.
- **Gotchas**: drag is pointer-only by design; keyboard reordering is the panel's Move up/down. Rail drags see only shown Projects, so a move lands relative to shown neighbours and hidden Projects keep their Registry slots around them. Rail command failures show as a one-line "Not moved" / "Not opened" with the message in its title (no room for more). The drop line is drawn from rects measured on every move, so rail scrolling mid-drag stays right.

## Protected
- UC1 Group rules: a Group's Projects stay together, a Group is never empty, deleting a Group ungroups its Projects in place, ids are never reused → Registry · `src-tauri/src/registry/groups.rs` (existing tests)
  red: `move_group` moved only the Group's first Project → `moving_a_group_keeps_its_projects_together_in_order`: "[c] a b [d]" vs "[c d] a b" · green after restore
  red: dropped `drop_empty_groups` from `place` → `moving_out_the_last_project_of_a_group_deletes_it` and `a_new_group_from_a_grouped_project_…` fail on the emptied Group still listed · green after restore
  red: `delete_group` left its Projects' `group` set → `deleting_a_group_ungroups_its_projects_in_place`: "a [b c]" vs "a b c" · green after restore
  red: new ids ignored `last_group_id` → `a_deleted_groups_id_is_never_given_again`: id 1 given twice · green after restore
- UC2 Old data still loads: a `registry.json` from before Groups loads ungrouped in its order; a stored Window view from before `sidebar` loads at Projects → Registry · `src-tauri/src/registry/groups.rs` (`an_old_registry_file_loads_ungrouped_in_its_order`), Window view · `src-tauri/src/window_view/view.rs` (`a_view_saved_before_the_sidebar_loads_at_the_projects_and_drops_its_open_rows`), both existing
  red: removed `default` from `Registry`'s serde attributes → "missing field `groups`" · green after restore
  red: `WindowView::default()` sidebar placed at a Worktree → "left: Sidebar { place: Worktree … } right: Sidebar { place: Projects … }" · green after restore
- UC3 The Window view stays consistent with the Registry: gone pins, recents and open Groups are dropped, a place whose target is gone or hidden becomes Projects, recents capped at 8, newest first, never pinned → Window view seam · `src-tauri/src/window_view/sidebar.rs` and `view.rs` (existing tests)
  red: kept gone pins / gone recents / gone open Groups (one at a time) → `what_left_the_registry_is_forgotten_…`: "/code/gone-too", "/code/gone", group 2 still listed · green after restore
  red: `forget_gone` kept a place not shown → same test: "Worktree /code/app-feat" vs "Projects" · green after restore
  red: cap 9, then recents appended oldest first → `going_to_a_worktree_puts_it_first_in_at_most_eight_recents`: nine entries, then w0 first · green after restore
  red: going to a pinned Worktree recorded it → `a_pinned_worktree_is_never_also_a_recent_one`: recents "w1, w2" vs "w2" · green after restore
  red: `resolve` stopped calling `Sidebar::forget_gone` → `an_open_here_lands_the_files_panel_on_its_worktree_…` fails (hiding the Worktree left the place on it) · green after restore
- UC4 A rail drag resolves to the right action: onto a Project makes a Group, onto a Group moves into it, between items moves, a no-op is null → `dropTarget` · `src/shell/rail-drag.test.ts` (existing tests)
  red: onto a Project returned a top-level move → "a Project dropped onto an ungrouped Project makes a Group with it" fails · green after restore
  red: onto a Group returned a top-level move → "a Project dropped onto a Group folder goes last in that Group" fails · green after restore
  red: every between-drop taken as "before" → four between/inside tests fail ("expected null to deeply equal …") · green after restore
  red: removed the unchanged check → "dropping where nothing changes is no drop": "expected { drop … } to be null" · green after restore
- UC5 The drill-down flow end to end: Projects, a Project, a Worktree, a file opens the Preview tab; Back returns to the Worktrees → Files panel · `src/files/files-panel.test.tsx` (new test "drilling from the Projects into a Worktree opens a clicked file in the Preview tab, and Back returns to the Worktrees")
  red: a single click opened with `keep: true` → `windowViewOpen` called with `"keep": true` instead of `false` · green after restore
  red: a file click opened nothing → "Number of calls: 0" · green after restore
  red: Back went to the oldest place → "Unable to find an element with the text: feat is hidden" · green after restore

No defects found. Skipped: rail folder drawing and drag wiring (`useRailDrag`), Projects panel Group management UI, Jump menu and filter (covered by mission tests, no new protection needed).
