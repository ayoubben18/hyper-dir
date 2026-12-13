# Task: Git status

**Status**: In dev
**Type**: Full-stack
**Created**: 2026-12-13
**Roadmap**: mac-daily-driver (depends on project-registry, worktree-watching, file-reader)

## Problem
The app shows Worktrees and their files but nothing about git: no branch state, no Changes, no recent commits. The Changes overview and the Git panel are placeholders.

## Outcome
Every Worktree's git status is always current: branch or detached HEAD, Upstream with ahead/behind, Changes (staged, not staged, untracked, conflicted) with status letters and line counts, any Operation in progress, and recent commits. The user sees it in the Changes overview, the Git panel (⌘⇧G) and the Files tree, and opens a changed file from any of them.

## Constraints / Notes
- Amended 2026-12-13 by window-views: computing stays app-wide (hidden or not). If window-views has landed, the Changes overview, rail count and Git panel filter through the Window view's `shown` set, and the Git panel lets go of a hidden Worktree.
- Read-only and offline: never `git fetch`. Ahead/behind come from refs on disk; a fetch in a terminal moves `refs/remotes/`, which the watcher reports. Every run keeps `GIT_OPTIONAL_LOCKS=0`, so `git status` never writes the index and never feeds the watcher back.
- Computed in the core for every registered Worktree (hidden or not, until window-views), at launch and after each `WorktreeChanged` (files or git, `rescan` included) and on `RegistryChanged` for new Worktrees. At most one run per Worktree in flight; changes during a run queue one rerun. At most 4 Worktrees at once. Missing projects have no status. Sent app-wide as one event per Worktree.
- Changes: `git status --porcelain=v2 -z --branch -uall`. Letters M A D R ? U (type change shows M, copy shows A, submodule shows M). A rename shows `old → new`. Every untracked file listed; over 5 000 Changes in one Worktree the list stops with "and N more", counts stay exact.
- A file both staged and not staged: in both lists in the Git panel (each with its own counts); one row in the Changes overview and the tree, its counts from `git diff HEAD --numstat` so they equal diff-viewer's All Diff (amended 2026-12-13 by diff-viewer); "N changed" counts files.
- Line counts: `git diff --numstat -z --no-ext-diff --no-textconv` for not staged, `--cached` for staged, and `HEAD` for files in both; an untracked text file counts all lines as added; binary or over 1 MB shows no count.
- Operation in progress: Merging, Rebasing n/m, Cherry-picking, Reverting, read from the Worktree's git dir; shown as a badge by the branch. Conflicted files (U) list under "Conflicts".
- Recent commits: last 10 of HEAD (short sha, subject, relative time); "Not pushed yet" on those not in the Upstream. No Upstream: none marked; detached: "No upstream. HEAD is not on a branch."
- Changes overview: Worktrees with Changes, grouped by Project in Registry order; "Checked Xs ago" + Refresh (reruns every Worktree and refreshes the Registry); "Read N side by side" (up to 3, beside); clean Worktrees listed at the end; count of changed files on the Changes rail button.
- Git panel: the focused Split's Worktree, or the Worktree row last clicked (Files tree, "Other worktrees of <project>"), until focus moves to another Tab. `{ open, worktree }` kept in the Window view. Empty: "Open a file or pick a worktree in Files to see its git status." Header: Project, branch, badges (Main, Locked, Detached, Operation), path, Copy path, Open in terminal, Reveal in Finder; then Upstream line, Conflicts / Staged / Not staged / Untracked or the clean note, Recent commits, Other worktrees.
- Open in terminal: Setting "Terminal app" (empty = Terminal) opens the Worktree folder with that app.
- Row click opens the file like a tree click (Preview tab; double-click keeps it). Deleted rows are not clickable until diff-viewer ("Diff arrives with the diff viewer").
- Tree (file-reader's): letter on changed file rows, a dot on collapsed folders holding Changes, "N changed"/Clean pill on Project and Worktree rows, ↑↓ on Worktree rows.
- Outside the blast radius: none.

## Architecture
Fit. Feature modules own their state behind the Core bridge, git goes through the Git seam, changes arrive as `WorktreeChanged`, and the Window view holds per-Window UI state; git status is one more module of that shape. The Git seam already expects status and log queries. New pieces: a `git_status` feature module (cache, scheduling, event), three Git seam queries, `line_count` on the Worktree files seam, and `src/git/` in the UI. Unlocks: diff-viewer reads the same Change list to choose what to diff; always-on can badge the menu bar from the same event.

```
WorktreeChanged / RegistryChanged ──▶ git_status (per-Worktree cache, ≤4 runs, one queued rerun)
                                         │ Repository::status · operation · log     worktree_files::line_count
                                         └──GitStatusChanged──▶ gitStatus resource ──▶ Changes · Git panel · tree
```

## Placement
- status, Upstream, ahead/behind, Changes, numstat → extend the Git seam: `Repository::status(worktree) -> WorktreeStatus` (parser `git/status.rs`)
- Operation in progress → extend the Git seam: `Repository::operation(worktree) -> Option<Operation>` from the per-worktree git dir (`layout()` from worktree-watching); worktree-files seam gains the Exception "`git/` reads operation files in the git dir"
- recent commits → extend the Git seam: `Repository::log(worktree, 10) -> Vec<Commit>` with `pushed` marks (`git/log.rs`)
- untracked line counts → extend the Worktree files seam: `line_count(&Confined) -> Option<u32>` (binary / over 1 MB → `None`)
- per-Worktree cache, scheduling, `git_status_get`, `git_status_refresh`, `GitStatusChanged` → introduce feature module `src-tauri/src/git_status/` behind the Core bridge (one more resource with `apply`, one event; extend), off the main thread through `blocking.rs` (file-reader M1)
- Git panel open state and Worktree → extend `window_view`: `git { open, worktree }`, `window_view_git`; Shell's local `gitOpen` state deleted
- Terminal app → extend Settings (`terminalApp`); opening → reuse `tauri-plugin-opener` (`open_path` with the app), command in `src-tauri/src/external.rs` (file-reader) taking a confined Worktree
- Reveal in Finder → reuse `file_reveal(worktree, "")`; Copy path → `navigator.clipboard`
- relative time → `Intl.RelativeTimeFormat` (covered)
- UI → introduce `src/git/` (Changes overview, Git panel, status letter, counts, ↑↓, Worktree pill, badges); replace the placeholders in `src/shell/panels.tsx` and `modes.ts`; extend file-reader's `src/files/` rows with marks

## Adopt or Build
Checked 2026-12-13.

| Piece | Verdict | Library | Why |
| --- | --- | --- | --- |
| porcelain v2 / numstat / log parsing | build on the Git seam (ADR-0001) | none | `-z` formats with fixed fields; the seam already parses `worktree list --porcelain -z` |
| ↳ | lost | typed-git 0.25.0 | created 2026-10, 3.8k downloads total, single project; spawns git itself, a second runner beside `git/run.rs` |
| ↳ | lost | stagesift-git-cli 0.1.7 | 344 downloads, last release 2026-11-05, no MSRV; same second-runner problem |
| relative time | covered | `Intl.RelativeTimeFormat` | built into WebKit |
| opening a terminal | covered | tauri-plugin-opener =2.7.3 (installed) | `open_path(path, Some(app))` runs `open -a` |

## UI Spec
Design supplied: `docs/prototypes/rail-git.html` (prototype step skipped). Copy its markup and styles, not its code: Changes overview (`changesHTML`, `.cg`, `.cw`, `.cnt`, `.side-sum`, `.watch`), Git panel (`renderGit`, `.gitp`, `.gh`, `.up`, `.gsec`, `.cm`, `.ow`, `.clean-note`), shared (`.gs` letters, `.ab`, `.pill`, `.bdg`, `.dd`). Not in the prototype: the Operation badge uses `.bdg` with `--warn`; a "Conflicts" section first with U letters; "and N more" as a `.hint` under the list; deleted rows dimmed with a title.

## Missions
- [x] Mission 1: Git seam — status, operation in progress and recent commits — verify: build
  - `Repository::status(worktree)`: `status --porcelain=v2 -z --branch -uall` + two `diff --numstat -z` → `WorktreeStatus { head, upstream, ahead, behind, changes, total }`; each `Change { path, from, staged, unstaged, untracked, conflict }` with letter and counts per side; cap 5 000
  - `Repository::operation(worktree)` → Merging / Rebasing { step, total } / CherryPicking / Reverting
  - `Repository::log(worktree, n)` → `Commit { sha, subject, time, pushed }`
  - `git.md` Interface; `worktree-files.md` Exception
- [ ] Mission 2: Git status end to end — Changes overview, Git panel, tree marks — verify: build
  - `worktree_files::line_count`
  - `src-tauri/src/git_status/`: cache per Worktree, follows `RegistryChanged` and `WorktreeChanged`, ≤4 concurrent, one queued rerun, untracked counts, `git_status_get`, `git_status_refresh`, `GitStatusChanged`; `bridge.rs`, `pnpm bindings`
  - `window_view`: `git { open, worktree }`, `window_view_git`, cleared when its Worktree leaves the Registry
  - Settings `terminalApp` + field in the Settings panel; `worktree_open_terminal(worktree)` in `external.rs`
  - UI: `gitStatus` resource; `src/git/` Changes overview and Git panel; Shell reads the Git panel state from the Window view (⌘⇧G, follows the focused Split); rail count; tree letters, folder dots, pills, ↑↓
  - docs: tech-stack (commands, event, Settings field)

## Mission Summaries
### Mission 1: Git seam — status, operation in progress and recent commits
- **Files**: `src-tauri/src/git/{mod.rs,status.rs,operation.rs,log.rs,layout.rs}`, `docs/seams/git.md`, `docs/seams/worktree-files.md`
- **Built**: three read queries on `Repository`, all through `git/run.rs`. `status` runs `status --porcelain=v2 -z --branch -uall`, then (only when something is staged or not staged) `diff --numstat -z --no-ext-diff --no-textconv` with `--cached` and without, and `diff HEAD` only when a file is on both sides and HEAD has a commit. `operation` reads `rebase-merge/msgnum,end`, `rebase-apply/next,last` (not `git am`), `MERGE_HEAD`, `CHERRY_PICK_HEAD`, `REVERT_HEAD` in the Worktree's own git dir (`rev-parse --git-dir`). `log` finds the checked-out branch's live Upstream (`for-each-ref` `%(HEAD)`/`%(upstream)`/`%(upstream:track)`), lists `rev-list --ignore-missing HEAD --not <upstream>` as unpushed, then `log --max-count=n -z --no-show-signature --ignore-missing HEAD`. `REVERT_HEAD` added to `layout.rs` `WORKTREE_STATE` so a revert reaches the watcher.
- **Verified**: `build` — `cargo fmt --check`, `cargo clippy --all-targets -D warnings`, `cargo test` (51 pass; `git::` 17), `check-docs.js` pass; seam checks (no `git` spawn outside `git/`, fs reads only in allowed modules) clean.
- **Tests changed**: parser tests in `status.rs`, `log.rs`; three repository tests in `git/mod.rs` (counts per side and against HEAD, unborn branch, linked Worktree Upstream/unpushed/its own Operation).
- **Integrates with**: re-exported `git::{WorktreeStatus, Operation, Commit}` (all `Serialize + Deserialize + specta::Type`). `repo.status(worktree: &Path) -> CoreResult<WorktreeStatus>`; `WorktreeStatus { head: Head, upstream: Option<Upstream { name: String, ahead: u32, behind: u32 }>, changes: Vec<Change>, total: u32 }`; `Change { path: PathBuf, from: Option<PathBuf>, letter: Letter, lines: Option<Lines>, staged: Option<Side>, unstaged: Option<Side> }`; `Side { letter, lines: Option<Lines> }`; `Lines { added: u32, removed: u32 }`; `Letter` serializes as `"M" | "A" | "D" | "R" | "?" | "U"`. Untracked = `letter == Untracked` (both sides `None`, `lines: None`: Mission 2 fills `lines` from `line_count`); conflict = `letter == Conflicted`; Staged/Not staged lists = `staged`/`unstaged` is `Some`. `repo.operation(worktree: &Path) -> CoreResult<Option<Operation>>`, `Operation` tagged by `kind`: `merging | rebasing { step: u32, total: u32 } | cherryPicking | reverting`. `repo.log(worktree: &Path, count: usize) -> CoreResult<Vec<Commit>>`, `Commit { sha: String (short), subject: String, time: f64 (Unix seconds), unpushed: bool }`. `status::MAX_CHANGES` (5 000) is crate-private in `git/`; re-export it if the UI needs it.
- **Shortcuts**: `#[cfg_attr(not(test), expect(dead_code, reason = "git_status calls it in mission 2"))]` on `status`, `operation`, `log` in `git/mod.rs`: Mission 2 removes them once `git_status` calls them.
- **Gotchas**: Shape differs from the plan's `{ head, upstream, ahead, behind }` and `{ untracked, conflict, pushed }`: ahead/behind live inside `Upstream`, untracked/conflict are `letter` values, and `pushed` became `unpushed` (false without an Upstream). A file deleted in the index but present on disk is two Changes with the same `path` (staged `D`, untracked `?`): key UI rows by more than `path`. Upstream is `None` when its remote branch is gone (no `# branch.ab`), and `log` marks nothing then. Before a first commit, a file on both sides has `lines: None`. `operation` uses `rev-parse --git-dir` (one run) rather than `layout()` (one run per Worktree).

## Protected
_Filled in by the protect step after the last mission._
