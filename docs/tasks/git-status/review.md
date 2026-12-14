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
- **Resolved** in window-views Mission 1: `WindowView::resolve` sets it; the Shell fallback is gone.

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

### ✅ [needs-judgment] `git_status` as its own seam → `/update-architecture`
- **What**: `src-tauri/src/git_status/` is the only caller of `Repository::status/operation/log`, owns the ≤4-runs schedule and the app-wide `gitStatus` resource; diff-viewer and always-on will read it.
- **Candidate**: `docs/seams/git-status.md` + index line; Check `grep -rnE '\.(status|operation|log)\(' src-tauri/src --include='*.rs' | grep -vE '^src-tauri/src/(git|git_status)/'`.
- **Against**: one feature module behind two existing seams; settings, registry and themes have no seam docs either.
- **Resolved** (docs/close-open-findings): `docs/seams/git-status.md` + index line, `settled`. The Check matches only calls with an argument (`\.(status|operation|log)\([^)]`), so `held.status()` in `search` is not a false hit; it prints nothing.

## PR review
PR #7 · seams 1 · rules 3 · security 1. Worst per axis: seams — worktree-files Check silently exempted `git_status/`; rules — a third copy of the Split cap; security — repository filter drivers ran during `status`/`diff`.

Applied ✅ (refactor commit after 873ef00):
- [seams] worktree-files Check anchors each exclusion (`git/`, not every `git*` module) — docs/seams/worktree-files.md
- [rules] "Read side by side" uses the Reader's `MOST_SPLITS` instead of a third copy — src/git/changes-overview.tsx, src/reader/split.tsx
- [rules] `changedCount` calls `unlisted` — src/git/changes.ts
- [rules] `GitPanelProps` in git-panel.tsx renamed `GitStatusPanelProps` — src/git/git-panel.tsx

Fixed ✅ (873ef00, `fix(git-status)`):
- [security] `git status` / `git diff` ran a file's clean filter, so a driver in a folder's `.git/config` executed a command at launch and on every change. The runner (`git/run.rs`) now passes `-c filter.<n>.{clean,smudge,process}=` and `required=false` for every driver from local or worktree config; global drivers (Git LFS) stay. Test `status_never_runs_a_filter_driver_from_the_repository_config`: red with the override removed ("the repository's clean filter ran"), green restored.

### ✅ [security] submodules' own filter drivers
- **Where**: `Repository::status` (`status` and `diff` recurse into populated submodules to check them dirty).
- **Why it matters**: the override lists only the parent repository's drivers; a filter defined in a submodule's config (`.git/modules/<name>/config`) can still run.
- **Suggested change**: pass `--ignore-submodules=dirty` to `status` and the numstat diffs (a submodule then shows M only for a new commit, not for edits inside it), or list drivers per submodule.
- **Resolved** in 35b301f: `status` and every diff pass `--ignore-submodules=dirty`; test `status_and_diff_never_run_a_filter_driver_from_a_submodules_config` (red before, green after).

## PR review (#23, docs/close-open-findings)
Seams 0 · Rules 2 · Security 0. Applied (refactor(review): PR review fixes): open-from-cli's lost-events entry names the code commit ac598ec, not the docs sync; app-foundation's PR #1 header says the rules finding is resolved [rules]. No open findings.
