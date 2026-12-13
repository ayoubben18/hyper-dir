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

## Actual — 2026-12-13, after review + doc sync (0f7c09b..5875a0f)

```
Window view (core)        [extended]   window_view/{lifecycle,visibility}.rs (new) · view.rs · mod.rs
                          + window_open · window_focus · windows_get · window_view_hide · window_view_show
                            · window_view_adopt · Visibility · Opening · WindowsChanged · …
                          ▲ called by  Menu · Window popover · Files tree · Projects panel · add card
                          └ now uses   Registry (RegistryChanged) · Worktree files (confine) · window-state plugin
                          → owns the native Windows as well as their views: builds, restores and closes
                            them (a user close drops the view unless last), and resolves each view's
                            shown Projects and Worktrees, Git panel Worktree and native title
        │
Shell (UI)                [extended]   window-popover.tsx (new) · shown.ts (new) · rail · projects-panel · add-project
                          + WindowPopover · useShown · shownIn · Shown
                          − "window" sidebar mode
                          └ now uses   Window view (core) · windows resource
                          → reads what the Window shows through `useShown`; rail, Projects panel and
                            add card hide, show and adopt per Window; the popover opens and focuses Windows
        │
Files tree (UI)           [extended]   files-panel.tsx · rows.ts · files-panel.test.tsx (new)
                          └ now uses   Shell `Shown`
                          → draws only shown Projects and Worktrees, with Hide on Project headers,
                            hidden-Worktree rows and a Hidden projects section
        │
Core bridge               [extended]   src/core/windows.ts (new) · index.ts · bindings.ts (generated)
                          + windows
                          → one more app-wide resource: the open Windows and their titles
        │
Reader (UI)               [touched]    labels.ts · tabs.tsx · split.tsx · reader.tsx
                          + drawnTabs
                          → Tabs of hidden Worktrees stay stored but are not drawn or chosen
        │
Git UI                    [touched]    changes-overview.tsx · git-panel.tsx
                          → Changes overview and Git panel list only shown Worktrees; the panel's
                            Worktree now comes resolved from the core
        │
Menu (core)               [touched]    menu.rs
                          + NewWindowRequested
                          → File › New Window ⌘N to the focused Window; Close Window ⌘⇧W under File;
                            the Window submenu lists open Windows
        │
Registry (core)           [touched]    registry/project.rs
                          + Registry::of (test only)
                          → one shared test fixture for building a Registry
        │
Worktree files (core)     [reduced]    worktree_files/confine.rs
                          → its test fixture now builds through `Registry::of`

also touched: tauri.conf.json (static Window removed) · capabilities/default.json · lib.rs · bridge.rs
· tech-stack.md · seams window-view + index · bindings.ts (generated) · 5 test files · 3 CSS files
```

## Drift — planned vs actual

| Module | Planned | Actual | |
|---|---|---|---|
| Window view (core) | `[extended]` | `[extended]` | as planned |
| Files tree (UI) | `[extended]` | `[extended]` | as planned |
| Shell (UI) | `[extended]` | `[extended]` | as planned; also gained `shown.ts`, the one reader of `shown` for every panel |
| Reader (UI) | `[touched]` | `[touched]` | as planned |
| Core bridge | `[touched]` | `[extended]` | **escalated** — the `windows` resource got its own file, `src/core/windows.ts` (M2) |
| Menu (core) | `[touched]` | `[touched]` | as planned |
| Git UI | also planned (if landed) | `[touched]` | as planned — git-status had landed; M1 also moved the Git panel Worktree rule into the core (git-status review finding) |
| Registry (core) | — | `[touched]` | **unplanned** — post-review cleanup added the shared test fixture `Registry::of`; no behaviour |
| Worktree files (core) | — | `[reduced]` | **unplanned** — same cleanup; its test fixture now calls `Registry::of`. Lifecycle also calls `confine` for `file` / `folder` Openings (M2) |

**Read**: the task landed where it was planned. The two unplanned rows are test-fixture consolidation, not a boundary crossed. The one real reach is Window view now calling Worktree files' `confine` to validate Openings, which the review flags as a seeding rule living in `lifecycle.rs` (review.md).
