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

## Actual — 2026-12-14, after review + doc sync (b77d4b0..19ca721)

```
File diff (core)          [NEW]        file_diff/mod.rs
                          + file_diff_get · FileDiff · DiffKind
                          └ now uses   Git seam (blob, diff) · Worktree files (confine, read) · Content classification
                          → reads one file's two versions for all, staged or not staged, takes git's
                            -U0 hunks as the counts, reads untracked as all added and conflicted
                            against the last commit, and goes stale when its path, its rename's old
                            path, git state or a rescan changes in its Worktree
        │
Diff view (UI)            [NEW]        reader/diff/index.tsx · text-diff.tsx · rows.ts · words.ts · diff.css
                          + DiffView · diffLines · foldsOf · unifiedRows · sideRows · wordMarks · …
                          └ now uses   fileDiff resource · Highlighter · virtual rows · diff@9.0.0 (words.ts only)
                          → renders a Diff unified or side by side (unified under 620 px), folds
                            unchanged runs over 8 lines, marks changed words, steps through changes
                            with ⌥↓ / ⌥↑, and shows notes for binary, images, submodule, mode and
                            no changes left
        │
Git seam                  [extended]   git/diff.rs · git/mod.rs
                          + blob · diff · Against · Rev · Blob · Diff · Hunk
                          ▲ called by  File diff (core)
                          → reads a file from HEAD or the index (size checked first, plain cat-file)
                            and git's -U0 ranges, rename, mode and submodule move, with external diff
                            and textconv off on every diff run
        │
Content classification    [NEW]        content.rs
                          + classify · limit · line_count · binary
                          ▲ called by  Worktree files · File diff (core)
                          → applies the text / image / binary / size limits to bytes from disk or git
        │
Worktree files            [reduced]    worktree_files/file.rs
                          → reads bytes and hands them to Content classification; its limits now live there
        │
Window view (core)        [touched]    window_view/view.rs · mod.rs
                          + window_view_split_view · SplitView · set_view · clear_styles
                          → keeps per Split its view (file or Diff), against and style override; an
                            open target can ask for the Diff, and a Diff style change clears overrides
        │
Reader (UI)               [extended]   reader/split.tsx · find/lines.tsx · seg.tsx · code-view.tsx
                          + useFindInLines · Seg · marked
                          └ now uses   Diff view (UI)
                          → the Split header switches File / Changes +a −d; find runs over any line
                            source through search_in_lines, for File and Diff views alike
        │
Changes and Git panel (UI) [touched]   git/change-row.tsx · git-panel.tsx · changes-overview.tsx
                          + changeOf
                          → rows open the file's Diff with their against; deleted rows open too
        │
Settings                  [touched]    settings/mod.rs · shell/settings-panel.tsx
                          + DiffStyle
                          → gains the Diff style default and its Settings panel row

also touched: Core bridge (bindings.ts, bridge.rs, core/file-diff.ts) · Theme tokens (tokens.css) ·
CONTEXT.md · tech-stack.md · seam docs (git, window-view, worktree-files) · 8 test fixtures ·
package.json · pnpm-lock.yaml
```

## Drift — planned vs actual

| Module | Planned | Actual | |
|---|---|---|---|
| File diff (core) | `[NEW]` | `[NEW]` | as planned |
| Diff view (UI) | `[NEW]` | `[NEW]` | as planned |
| Git seam | `[extended]` | `[extended]` | as planned |
| Content classification | `[NEW]` | `[NEW]` | as planned; also took `line_count` from Worktree files |
| Worktree files | `[touched]` | `[reduced]` | heavier deletion than predicted — its classification and line counting moved into Content classification (M1, M2) |
| Window view (core) | `[extended]` | `[touched]` | lighter by the derivation rule only (no new file); the capability landed as planned |
| Reader (UI) | `[extended]` | `[extended]` | as planned |
| Changes and Git panel (UI) | `[touched]` | `[touched]` | as planned |
| Settings | `[touched]` | `[touched]` | as planned |

**Read**: the task landed where the plan said; no unplanned module. The one shift is Worktree files giving up more than its limits: `line_count` moved too, so git-status and the Diff count lines through one place.
