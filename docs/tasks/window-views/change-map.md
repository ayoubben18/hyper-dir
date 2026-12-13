# Change Map: Window views

## Planned — 2026-12-13, at task creation
_Predicted from missions 1–2. Not edited afterwards; drift is measured against it._

```
Window view (core)        [extended]   M1 · M2
                          + window_open · window_focus · window_view_hide · window_view_show
                            · window_view_adopt · WindowsChanged · …
                          └ will use   Registry (RegistryChanged) · Store · tauri-plugin-window-state
                          ▲ will be called by  Menu · Window popover · Files tree · Projects panel
                          → owns the native Windows as well as their views: opens, restores and closes
                            them, and resolves which Projects and Worktrees each one shows
        │
Files tree (UI)           [extended]   M1
                          └ will use   Window view (core)
                          → shows only the Window's shown Projects and Worktrees, with Hide on Project
                            headers, hidden-Worktree rows and a Hidden projects section
        │
Shell (UI)                [extended]   M1 · M2
                          + window-popover.tsx
                          └ will use   Window view (core)
                          → rail, Projects panel and add card hide and show per Window; the Window
                            popover opens Windows and lists the open ones
        │
Reader (UI)               [touched]    M1
                          → Tabs of hidden Projects and Worktrees are left undrawn
        │
Core bridge               [touched]    M2
                          + windows resource
                          → one more app-wide resource: the list of open Windows
        │
Menu (core)               [touched]    M2
                          + NewWindowRequested
                          → File › New Window ⌘N and a custom Close Window ⌘⇧W

also planned: tauri.conf.json (static Window removed) · capabilities/default.json · bindings.ts (generated) · tech-stack.md · git-status UI (only if landed)
```
