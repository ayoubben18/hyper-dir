# Post-Implementation Review: Sidebar drill-down and Groups
**Reviewed**: 2026-12-14   **Scope**: missions 1–4 + protect / commits 4d68089..ea52ab0

## Applied — safe fixes ✅ (commit 3924c31)
- [slop-defender] new Group id is `last_group_id + 1`; the `max(groups, last_group_id)` chain guarded a state no shipped file can reach — src-tauri/src/registry/groups.rs
- [slop-defender] dropped the git-ignored prototype path from the Files panel's header comment — src/files/files.css

## Open — need your judgment ⬜
### [cleaner-architecture] `registry_group_create` drops the new Group's id
- **Files**: src-tauri/src/registry/mod.rs (`registry_group_create`), src/shell/rail.tsx (`onDrop`)
- **Why it matters**: the rail re-derives the id by finding the first listed Project's `group` in the returned Registry, a rule of the implementation that leaked into the UI and into the tracker as a gotcha.
- **Suggested change**: return `GroupId` from the command (it still saves and emits `RegistryChanged`), regenerate bindings, and use it directly in the rail.

### [reusability-inspector] second copy of "which Project the Files panel is in"
- **Files**: src/shell/rail.tsx (`currentProject`), src/files/level.tsx (`resolve`, `findWorktree`)
- **Why it matters**: two places resolve a Place; they already differ when a project place names a Project the Window does not show (the rail marks it current, the Files panel shows Projects).
- **Suggested change**: move `At`, `resolve` and `findWorktree` into src/shell/shown.ts and build the rail's `currentProject` on `resolve`.

## Checked, dropped
- [cleaner-architecture] `WindowView.expanded` keyed Project → Worktree with an empty Project level: flattening needs owner lookups; the tracker settled the shape.
- [cleaner-architecture] `WindowView::go` and `Sidebar::forget_gone` both send a hidden place to Projects: `go` also keeps a hidden Worktree out of recents.
- [slop-defender] `#[serde(default)]` on `Project.group`, guards in `rail-drag.ts`, `MenuButton` options: harmless or each used.
- [reusability-inspector] outside-press closing in `MenuButton` / `tab-menu.tsx` / `window-popover.tsx`: each differs (button exclusion, blur, arrow keys).
- [reusability-inspector] `entryOf` vs `topLevelEntry`, `.fp-menu` vs `.tab-menu`: different inputs and different styling.

## Architecture sync
Applied: `docs/seams/window-view.md` Files line names `sidebar.rs` (commit follows).

### ⬜ "Files panel" is undefined in CONTEXT.md, and the code calls it `Sidebar`
- **Files**: CONTEXT.md (Window view, Pinned worktree, Recent worktrees), src-tauri/src/window_view/sidebar.rs, src/core/window-view.ts
- **Suggested change**: add a **Files panel** term, then either rename the `Sidebar` type or accept "Sidebar" as its synonym. Route to `/domain-model`.

## PR review
Seams: 1 (applied) · Rules: 3 (2 applied, 1 open) · Security: clean.
Applied: `window-view.md` again names `focused(app)`, every file in `window_view/` and the Opening → Visibility mapping; `Registry::has_group` replaces two outside lookups into `groups`; `Where` / `r#where` became `SplitChoice` / `split`.

### ⬜ [rules] the rail derives its entries twice
- **Files**: src/shell/rail.tsx (`RailProjects`: `entries` and the render loop)
- **Why it matters**: the drag model and the drawn buttons repeat the open-Group rule; if they drift, `measure` skips unmatched keys and drops land wrong with no error.
- **Suggested change**: build one `{ item, isOpen, entry }` list, render from it and flatten it for `useRailDrag`.
