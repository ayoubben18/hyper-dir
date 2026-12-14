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
