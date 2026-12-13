# Change Map: Diff viewer

## Planned — 2026-12-13, at task creation
_Predicted from missions 1–2. Not edited afterwards; drift is measured against it._

```
File diff (core)          [NEW]        M2
                          + file_diff_get · FileDiff
                          └ will use   Git seam (blob, diff) · Worktree files (read) · Content classification
                          → composes one file's Diff (both sides, hunks, git's counts) against all,
                            staged or not staged, re-read when its Worktree changes
        │
Diff view (UI)            [NEW]        M2
                          └ will use   Core bridge (fileDiff resource) · Highlighter · virtual rows · diff@9.0.0
                          → renders a Diff unified or side by side, folds unchanged runs, marks changed
                            words, jumps between changes
        │
Git seam                  [extended]   M2
                          + Repository::blob · Repository::diff
                          ▲ will be called by  File diff (core)
                          → reads the last-commit and index versions of a file and git's changed line
                            ranges, mode change and submodule move
        │
Content classification    [NEW]        M1
                          + classify
                          ▲ will be called by  Worktree files · File diff (core)
                          → one place applies the text / image / binary / size limits to any bytes,
                            from disk or from git
        │
Worktree files            [touched]    M1
                          → reads bytes and hands them to content classification instead of
                            classifying inline
        │
Window view (core)        [extended]   M2
                          + window_view_split_view
                          → remembers per Split whether it shows the file or its Diff, against what,
                            and its diff style override
        │
Reader (UI)               [extended]   M2
                          └ will use   Diff view (UI)
                          → the Split header switches File / Changes; find takes a line source so it
                            searches a Diff too
        │
Changes and Git panel (UI) [touched]   M2
                          → rows open the file's Diff with their `against`; deleted rows become clickable
        │
Settings                  [touched]    M2
                          → gains the Diff style default and its Settings panel row

also planned: Core bridge (bindings.ts, bridge.rs) · Theme tokens (--add-word-bg, --del-word-bg) · tech-stack.md · CONTEXT.md
```
