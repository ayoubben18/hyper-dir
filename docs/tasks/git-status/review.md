# Post-Implementation Review: Git status
**Reviewed**: 2026-12-13   **Scope**: missions 1–2 + protect / commits c68ae2f..b803a69

## Applied — safe fixes ✅ (commit 8234737)
- [slop-defender] inlined pass-throughs `otherWorktrees` and `letterWord`; `LETTER_WORDS` moved beside `StatusLetter` — src/git/changes.ts, src/git/marks.tsx, src/git/git-panel.tsx
- [reusability-inspector] "focused Split shows this file" now calls `sameFile` — src/git/changes-overview.tsx, src/git/git-panel.tsx
- [reusability-inspector] branch chip and Locked badge extracted as `BranchName` and `LockedBadge` beside `headName` (five and two copies before) — src/shell/worktree-row.tsx, src/git/*, src/files/files-panel.tsx

## Open — need your judgment ⬜
### [cleaner-architecture] the Git panel's Worktree is decided in two places
- **Files**: src-tauri/src/window_view/view.rs (`WindowViews::change`, `GitPanel.worktree`), src/shell/shell.tsx (`git?.worktree ?? shown?.worktree`)
- **Why it matters**: `GitPanel.worktree` is set only when focus moves to another Tab, so a restored view or a panel opened before any focus change holds `None`, and the Shell falls back to the focused Split's Worktree. The rule is split across the Window view seam; the next reader of the panel state (window-views, always-on) has to copy the Shell's fallback or show nothing.
- **Suggested change**: resolve the panel's Worktree inside `window_view` (picked Worktree, else the focused Tab's) when the payload is built, like `shown`; the Shell passes `git.worktree` through. Changes the Window view interface and its seam doc.

## Clean lenses
- slop-defender: no further findings. Checked: full diff of src-tauri/src and src/, both new test files.
- reusability-inspector: no further findings. Checked: src/, git/, git_status/, external.rs, worktree_files/, window_view/, settings/.
- cleaner-architecture: one finding above. Checked: seams git, window-view, worktree-files, core-bridge; git_status, window_view, external.rs, src/core, src/git, src/shell.

## Checked, dropped
- [cleaner-architecture] `Schedule` split from the wiring in `git_status/mod.rs` — the guarded rules live in it; the wiring is thin and its missing test is recorded in Protected
- [cleaner-architecture] four consumers repeat `byWorktree(...)` and the Projects × statuses join — one line each, all through `changes.ts`
- [cleaner-architecture] untracked `lines` filled in `git_status`, not the Git seam — the Git seam must not read Worktree files (Placement)
- [slop-defender] `checked === null` / `commit.time !== null` guards — specta types `f64` as `number | null`
- [slop-defender] `latestToggle` ref in shell.tsx — needed by the once-registered keydown listener
- [reusability-inspector] `openFromList(f, false)` equals `showHere(f)` — different meanings; Placement names `openFromList`
- [reusability-inspector] `window_view_git`'s "not registered" error text matches `confine.rs` — `confine` also canonicalises and fails on a missing folder
- [reusability-inspector] `git_status::Schedule` vs `worktree_watch`'s worker — different concurrency models

## Architecture sync
Applied in place (commit below): Core bridge `fold` settled with its exemplar; tech-stack opener use; CONTEXT.md Settings terminal app, **Git panel**, **Changes overview**.

### ⬜ [needs-judgment] `git_status` as its own seam → `/update-architecture`
- **What**: `src-tauri/src/git_status/` is the only caller of `Repository::status/operation/log`, owns the ≤4-runs schedule and the app-wide `gitStatus` resource; diff-viewer and always-on will read it.
- **Candidate**: `docs/seams/git-status.md` + index line; Check `grep -rnE '\.(status|operation|log)\(' src-tauri/src --include='*.rs' | grep -vE '^src-tauri/src/(git|git_status)/'`.
- **Against**: one feature module behind two existing seams; settings, registry and themes have no seam docs either.
