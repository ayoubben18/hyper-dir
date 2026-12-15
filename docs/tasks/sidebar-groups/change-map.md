# Change Map: Sidebar drill-down and project Groups

## Planned — 2026-12-14, at task creation
_Predicted from missions 1–4. Not edited afterwards; drift is measured against it._

```
Registry (core)           [extended]   M1
                          + Group · registry_group_create · registry_group_rename · registry_group_delete
                          + registry_move_project · registry_move_group · Project.group
                          ▲ will be called by  Files panel · Rail · Projects panel
                          → keeps the user's order of Projects and their Groups, enforcing that a Group's
                            Projects stay together and a Group is never empty
        │
Window view (core)        [extended]   M1 · M2
                          + WindowView.sidebar · window_view_go · window_view_pin · window_view_open_group
                          + Opening::Projects
                          − ExpandedProject.open · Opening::Group
                          → remembers per Window where the Files panel is, its pinned and recent Worktrees
                            and its open Groups, and moves the Files panel's place on every landing
        │
Files panel (UI)          [rewritten]  M3
                          └ will use   Window view (core) · Registry (core)
                          → shows one level at a time (Projects under Groups, a Project's Worktrees, one
                            Worktree's tree) with history, a breadcrumb, a Jump menu and a filter
        │
Rail (UI)                 [extended]   M4
                          + rail-drag.ts
                          → draws Groups as folders that open and close, and reorders and groups Projects
                            by dragging
        │
Projects panel (UI)       [extended]   M4
                          → makes, renames and deletes Groups and moves a Project between them
        │
Window popover (UI)       [touched]    M1
                          → opens a Window over "Chosen projects" instead of "A group of projects"

also planned: CONTEXT.md · docs/seams/window-view.md · docs/architecture/tech-stack.md · generated bindings.ts · open_paths (rename)
```

## Actual — 2026-12-14, after review + doc sync (4d68089..a567d0f)

```
Registry (core)           [extended]   registry/groups.rs · registry/mod.rs · registry/project.rs
                          + registry_group_create · registry_group_rename · registry_group_delete
                          + registry_move_project · registry_move_group · Group · GroupId · …
                          ▲ called by  Files panel · Rail · Projects panel · Window view (core)
                          → owns the user's top-level order of Projects and Groups: a Group's Projects
                            stay together, an emptied Group disappears, and Group ids are never reused
        │
Window view (core)        [extended]   window_view/sidebar.rs · view.rs · reach.rs · mod.rs
                          + window_view_go · window_view_pin · window_view_open_group · Sidebar · Place
                          − window_view_expand_project · ExpandedProject · Place (now Where)
                          └ now uses   Registry (core) (Groups, to drop gone open Groups)
                          → keeps each Window's Files panel place, pins, recents and open Groups, moves
                            the place on landings, and keys expanded folders by Project then Worktree
        │
Files panel (UI)          [extended]   files-panel.tsx · level.tsx · list-levels.tsx · tree-level.tsx · places.ts · menu.tsx
                          + usePlaces · resolve · TreeLevel · ProjectsLevel · WorktreesLevel · MenuButton · …
                          − treeRows(shown, …) (now one Worktree's expanded set)
                          └ now uses   Registry (core) topLevel · Window view (core) go/pin/openGroup
                          → shows one level at a time (Projects under Groups, a Project's Worktrees, one
                            Worktree's tree) with Back/Forward history the Shell holds, a breadcrumb,
                            a Jump menu and a `/` filter
        │
Rail (UI)                 [extended]   rail.tsx · rail-drag.ts
                          + dropTarget · useRailDrag
                          └ now uses   Registry (core) move/create commands · Window view (core) openGroup
                          → draws Groups as Discord-style folders that open in place, and reorders,
                            groups and ungroups Projects by pointer dragging
        │
Projects panel (UI)       [touched]    projects-panel.tsx · projects.css
                          → creates, renames and deletes Groups, moves a Project into a Group and up or
                            down the order
        │
Core bridge (UI side)     [touched]    core/registry.ts · core/index.ts · bindings.ts
                          + topLevel · TopLevelItem · Destination
                          ▲ called by  Files panel · Rail · Projects panel
                          → turns the flat Project list into the Group-aware top level every panel walks
        │
Shell navigation (UI)     [touched]    navigation.ts · shell.tsx · panels.tsx
                          + renameGroup
                          → can send the Projects panel straight to renaming a Group, and holds the Files
                            panel's history across panel switches

also touched: window-popover.tsx · open_paths (rename) · error.rs (EmptyName) · bridge.rs · CONTEXT.md · docs/seams/window-view.md · tech-stack.md · 5 test fixtures
```

## Drift

| Finding | Module | Why |
|---|---|---|
| Unplanned | Core bridge (UI side) | M3 and M4 both walk Projects grouped by Group, so `topLevel` landed in `core/registry.ts` to be shared |
| Unplanned | Shell navigation (UI) | M4's drop onto a Project makes a Group and must open the Projects panel on its rename (`renameGroup`); M3 hoisted `usePlaces` into the Shell |
| Lighter | Files panel | planned `[rewritten]`, derived `[extended]`: `files-panel.tsx` was rewritten (266+/264−), its logic split into five new level files |
| Lighter | Projects panel | planned `[extended]`, derived `[touched]`: no new file, but 355 added lines in `projects-panel.tsx` |

Routes: none needed. Both unplanned rows stay inside the UI and cross no bounded context.
