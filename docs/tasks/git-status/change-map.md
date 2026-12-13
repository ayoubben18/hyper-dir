# Change Map: Git status

## Planned — 2026-12-13, at task creation
_Predicted from missions 1–2. Not edited afterwards; drift is measured against it._

```
Git status (core)         [NEW]        M2
                          + git_status_get · git_status_refresh · GitStatusChanged
                          └ will use   Git seam · Worktree files (line_count) · Registry (RegistryChanged)
                                       · Worktree watch (WorktreeChanged)
                          → keeps every registered Worktree's git status current, at most four runs
                            at once with one queued rerun each, and sends each update to every Window
        │
Git seam                  [extended]   M1
                          + Repository::status · Repository::operation · Repository::log
                          ▲ will be called by  Git status (core)
                          → reads a Worktree's branch, Upstream, ahead/behind, Changes with line counts,
                            Operation in progress and recent commits
        │
Changes and Git panel (UI) [NEW]       M2
                          └ will use   Core bridge (gitStatus resource) · Window view (core) · Reader open target
                          → the Changes overview across Projects and the Git panel for one Worktree,
                            each changed file opening in a Split
        │
Window view (core)        [extended]   M2
                          + window_view_git
                          → remembers per Window whether the Git panel is open and which Worktree it shows
        │
Files tree (UI)           [extended]   M2
                          └ will use   Core bridge (gitStatus resource)
                          → marks changed files with their letter, collapsed folders holding Changes with
                            a dot, and Project and Worktree rows with "N changed" and ↑↓
        │
Worktree files (core)     [touched]    M2
                          + line_count
                          ▲ will be called by  Git status (core)
                          → counts the lines of an untracked text file, none for binary or over 1 MB
        │
Settings                  [touched]    M2
                          + terminalApp
                          → remembers which app "Open in terminal" uses
        │
Shell (UI)                [touched]    M2
                          → the Git panel's open state comes from the Window view, the Changes rail
                            button shows a count, and the placeholders are gone

also planned: external.rs (worktree_open_terminal) · bridge.rs · generated bindings.ts · tech-stack.md
· seam docs git.md, worktree-files.md
```
