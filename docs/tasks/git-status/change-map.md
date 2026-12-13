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

## Actual — 2026-12-13, after review + doc sync (c68ae2f..5307915)

```
Git status (core)         [NEW]        git_status/mod.rs · git_status/schedule.rs
                          + git_status_get · git_status_refresh · setup · GitStatus · GitStatuses · GitStatusChanged
                          └ now uses   Git seam · Worktree files (line_count) · Registry · Worktree watch
                          → keeps every registered Worktree's status, Operation and last 10 commits cached,
                            at most four runs at once with one queued rerun each, and sends each result
                            to every Window
        │
Git seam                  [extended]   git/status.rs · git/log.rs · git/operation.rs · git/mod.rs
                          + Repository::status · Repository::operation · Repository::log · WorktreeStatus · Commit · Operation · …
                          ▲ called by  Git status (core)
                          → parses porcelain v2 status and numstat into Changes with letters and line counts,
                            reads the Operation from the Worktree's own git dir, and marks unpushed commits
        │
Changes and Git panel (UI) [NEW]       src/git/changes-overview.tsx · git-panel.tsx · marks.tsx · changes.ts
                          + ChangesOverview · GitStatusPanel · StatusLetter · AheadBehind · ChangedPill · treeMarks · …
                          └ now uses   Core bridge (gitStatus) · Window view · Reader (openFromList, sameFile)
                          → the Changes overview across Projects and the Git panel for one Worktree;
                            every non-deleted change row opens its file in a Split
        │
Core bridge (UI)          [extended]   src/core/resource.ts · src/core/git-status.ts
                          + gitStatus · fold
                          ▲ called by  Changes and Git panel · Files tree · Shell
                          → resources can now patch the held value with `fold`, holding events that
                            arrive before the first read; gitStatus folds per Worktree revision
        │
Window view (core)        [touched]    window_view/view.rs · window_view/mod.rs
                          + window_view_git · GitPanel
                          → stores per Window whether the Git panel is open and its Worktree, follows focus
                            to another Tab, and forgets a Worktree that left the Registry
        │
Files tree (UI)           [touched]    src/files/files-panel.tsx
                          └ now uses   Changes and Git panel (marks, treeMarks)
                          → letters on changed files, dots on collapsed folders, pills and ↑↓ on Project and
                            Worktree rows; a Worktree row click points the Git panel at it
        │
Shell (UI)                [touched]    shell.tsx · rail.tsx · panels.tsx · worktree-row.tsx · settings-panel.tsx
                          + BranchName · LockedBadge
                          → reads the Git panel state from the Window view (⌘⇧G), counts changed files on the
                            Changes rail button, and edits the terminal app in Settings
        │
Worktree files (core)     [touched]    worktree_files/file.rs
                          + line_count
                          ▲ called by  Git status (core)
                          → counts an untracked text file's lines like git, none for binary or over 1 MB
        │
Reader (UI)               [touched]    src/reader/labels.ts
                          + openFromList
                          ▲ called by  Files tree · Changes and Git panel
                          → one open target shared by tree clicks and change rows (Preview tab, double-click keeps)

also touched: Settings (terminalApp) · external.rs (worktree_open_terminal) · bridge.rs · lib.rs
· Theme tokens (tokens.css --st-* letter colours) · generated bindings.ts · git/fixtures.rs
· tech-stack.md · CONTEXT.md · seam docs git, worktree-files, window-view, core-bridge
```

## Drift — planned vs actual

| Module | Planned | Actual | |
|---|---|---|---|
| Git status (core) | `[NEW]` | `[NEW]` | as planned |
| Git seam | `[extended]` | `[extended]` | as planned |
| Changes and Git panel (UI) | `[NEW]` | `[NEW]` | as planned |
| Window view (core) | `[extended]` | `[touched]` | lighter — no new file; the Git panel fit in the existing view |
| Files tree (UI) | `[extended]` | `[touched]` | lighter — marks live in `src/git/`, the tree only renders them |
| Worktree files (core) | `[touched]` | `[touched]` | as planned |
| Settings | `[touched]` | `[touched]` (tail) | as planned |
| Shell (UI) | `[touched]` | `[touched]` | as planned; post-review cleanup added `BranchName` / `LockedBadge` |
| Core bridge (UI) | (used only) | `[extended]` | **unplanned** — M2 had to implement `fold` in `resource.ts`; the seam doc described it but no code existed |
| Reader (UI) | — | `[touched]` | **unplanned** — M2 extracted `openFromList` so change rows and tree clicks share one open target |
| Theme tokens | — | `[touched]` (tail) | **unplanned** — M2 added `--st-*` status letter colours to `tokens.css` |

**Read**: the task landed where it was planned. The one real reach is the Core bridge: the plan assumed `fold` existed because the seam doc listed it as introducing; M2 built it. The Reader and Theme tokens edits are small and local.
