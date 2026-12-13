# Task: Git status

**Status**: Completed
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
- [x] Mission 2: Git status end to end — Changes overview, Git panel, tree marks — verify: build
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

### Mission 2: Git status end to end — Changes overview, Git panel, tree marks
- **Files**: `src-tauri/src/git_status/{mod.rs,schedule.rs}` (new), `src-tauri/src/{lib.rs,bridge.rs,external.rs}`, `src-tauri/src/git/mod.rs`, `src-tauri/src/worktree_files/{mod.rs,file.rs}`, `src-tauri/src/settings/mod.rs`, `src-tauri/src/window_view/{mod.rs,view.rs}`, `src/core/{bindings.ts,git-status.ts (new),resource.ts,window-view.ts,index.ts}`, `src/git/{changes.ts,relative-time.ts,marks.tsx,change-row.tsx,changes-overview.tsx,git-panel.tsx,git.css}` (new), `src/files/{files-panel.tsx,files.css}`, `src/reader/labels.ts`, `src/shell/{shell.tsx,panels.tsx,modes.ts,rail.tsx,icons.tsx,settings-panel.tsx,shell.css}`, `src/theme/tokens.css`, `docs/architecture/tech-stack.md`, `docs/seams/{worktree-files.md,window-view.md}`
- **Built**: `worktree_files::line_count(&Confined) -> Option<u32>` (shares `PLAIN_LIMIT` and the NUL probe with `read`). `git_status` feature module: `Schedule` (pure bookkeeping: known Worktree → Project, cache, waiting queue, running set with one rerun flag, ≤4 runs) driven by `RegistryChanged` (reconcile: new Worktrees computed, departed ones dropped, Missing projects skipped), `WorktreeChanged` (`listen_any`) and launch; each run `off_main` (via `tauri::async_runtime::spawn`) does `discover` → `status` (untracked `lines` filled from `line_count`) → `operation` → `log(10)`. A failed run keeps the last status and sends nothing. Types `GitStatus { project, worktree, revision, checked, status, operation, commits }`, `GitStatuses { revision, worktrees }`; commands `git_status_get`, `git_status_refresh`; event `GitStatusChanged(GitStatus)`. Mission 1's `expect(dead_code)` removed; `git::{Letter, Lines}` re-exported. `WindowView.git: GitPanel { open, worktree }` (serde default), `window_view_git(open?, worktree?)` (`notRegistered` for an unknown Worktree); `WindowViews::change` points the panel at the focused Split's Worktree whenever the focused Tab changes; `drop_projects` became `forget(removed, gone)`, also clearing a Git panel Worktree that left the Registry. Settings `terminalApp` (default `""`); `external::worktree_open_terminal(worktree)` confines `""` then `open_path(path, Some(app))`. UI: `fold` implemented in `resource.ts` (patches buffered until the first read lands, then folded; `fold` decides staleness per Worktree, not the held revision); `gitStatus` resource folds by Worktree revision. `src/git/`: Changes overview, Git panel (header, badges incl. Operation, Copy path / Open in terminal / Reveal in Finder, Upstream line, Conflicts / Staged / Not staged / Untracked or clean note, "and N more", Recent commits with `Intl.RelativeTimeFormat` and "Not pushed yet", Other worktrees), shared marks. Shell reads `view.git`; ⌘⇧G and Hide call `window_view_git`; panel shows `git.worktree ?? focused Tab's Worktree`. Rail Changes badge; tree letters, folder dots, pills, ↑↓; tree Worktree row click also picks it for the Git panel. Settings "Terminal app" field (saves on blur / Return). `--st-*` letter colours in `tokens.css`. `openFromList(file, keep)` in `reader/labels.ts` is the one tree-click open target (Files tree and change rows).
- **Verified**: `build` — `cargo fmt --check`, `cargo clippy --all-targets -D warnings`, `cargo test` (51 pass, bindings current), `pnpm typecheck`, `pnpm lint`, `pnpm build`, `pnpm test` (21 pass), `check-docs.js` pass; seam checks (Core bridge, Theme tokens, Git, Worktree files, Window view greps) clean.
- **Tests changed**: fixtures gained the new required fields only: `terminalApp: ""` in `src/core/resource.test.tsx`, `src/shell/settings-panel.test.tsx`, `src/theme/theme.test.ts`; `git` in `src/reader/markdown/markdown-view.test.tsx`; `window_view/view.rs` test calls `forget(…, |_| false)` (renamed from `drop_projects`).
- **Not verified**: visual check in the running app (layout of the Git panel, overview, tree pills, rail badge); Open in terminal with a custom app; no tests yet for `Schedule`, `fold`, `line_count` or the UI (protect step).
- **Integrates with**: diff-viewer reads the same `gitStatus` resource (`GitStatus.status.changes`, sides for Staged/Not staged diffs) and enables deleted rows in `src/git/change-row.tsx` (today `disabled`, title "Diff arrives with the diff viewer"); always-on can count Changes from `GitStatusChanged` (`changedCount` in `src/git/changes.ts` for the UI). window-views: filter overview, rail count and Git panel through `shown` (today every Worktree).
- **Gotchas**: `GitStatuses` may hold Worktrees that left the Registry (no removal event): the UI always reads statuses through the Registry. `checked` is `f64`, so specta types it `number | null`. "N changed" counts one file per path (a staged `D` + untracked `?` pair counts once; the later Change wins) plus `total − listed` past the cap. Refresh calls `registry_refresh` and `git_status_refresh` together; `git_status_refresh` returns at once, so "Checking the disk…" shows only while the Registry refresh runs.

## Protected
- UC1 Scheduling: at most 4 Worktrees compute at once; one run per Worktree in flight; changes during a run queue exactly one rerun; a Worktree that left the Registry loses its status and is not rerun → `Schedule` (`reconcile`, `request`, `start`, `finish`) · `src-tauri/src/git_status/schedule.rs`
  red: `RUNS` 5 → "left: [app-0 … app-4] right: [app-0 … app-3]"; running Worktree requeued on request → panicked at "two runs of one Worktree"; every change queued → same; departed not dropped from cache → "assertion failed: schedule.cached().is_empty()"; "still known" guard removed from `finish` → "assertion failed: sent.is_none()" · green after restore
- UC2 A real merge conflict is a `U` Change while `operation` reports Merging; past 5 000 Changes the list stops and `total` stays exact → `Repository::status` / `Repository::operation` on a fixture repo · `src-tauri/src/git/mod.rs`; cap through `status::parse` · `src-tauri/src/git/status.rs`
  red: `u` record lettered M → "left: [(\"f.txt\", Modified)] right: [(\"f.txt\", Conflicted)]"; `total` taken after truncating → "left: 5000 right: 5001" · green after restore. Rename `from`/R and untracked `?` were already covered by Mission 1 (`status_counts_each_side…`), so not duplicated. Added `fixtures::git_fails` so the conflicting merge runs through `git::fixtures`.
- UC3 Line count of an untracked file, as git's numstat counts it (2 for `a\nb\n` and for `a\nb`, checked against `git diff --no-index --numstat`); none for binary or over 1 MB → `worktree_files::line_count` · `src-tauri/src/worktree_files/file.rs`
  red: unterminated last line not counted → "left: Some(1) right: Some(2)"; NUL probe skipped → "left: Some(2) right: None"; size limit skipped → "left: Some(524289) right: None" · green after restore
- UC4 A Window view saved before the Git panel existed still loads with its Tabs; a Git panel lets go of a Worktree that left the Registry (other Windows keep theirs); Settings saved before `terminalApp` load with "" → serde load path (`serde_json`, as `store::load`) and `WindowViews::{holds_any, forget}` · `src-tauri/src/window_view/view.rs`, `src-tauri/src/settings/mod.rs`
  red: struct-level `serde(default)` dropped → "missing field `git`" and "missing field `terminalApp`"; `forget` keeps the Worktree → "left: GitPanel { open: true, worktree: Some(\"/code/app-feat\") } right: … None" · green after restore
- UC5 The `gitStatus` resource replaces one Worktree's status, drops one older than it holds for that Worktree, and folds those sent before the first read lands → `useResource(gitStatus)` with a deferred `gitStatusGet` · `src/core/resource.test.tsx`
  red: per-Worktree revision check removed → "expected { '/code/app': [ 'stale.ts' ] … } to deeply equal { '/code/app': [ 'a.ts' ] … }"; patches before the read discarded → missing `/code/app-feat`; fold replaces the whole list → same · green after restore
- UC6 Changes overview: changed Worktrees grouped by Project in Registry order, clean ones last; a change row opens its file as a tree click does (`windowViewOpen` with `where: "here", keep: false`); a deleted row is disabled; Git panel without a Worktree shows "Open a file or pick a worktree in Files to see its git status." → `<ChangesOverview />`, `<GitStatusPanel />` under `fakeCore` · `src/git/changes-overview.test.tsx`
  red: Registry order reversed → "expected 'Aappmain…' to contain 'api'"; clean Worktree grouped → "Unable to find … 3 changed files in 2 worktrees."; row click keeps the Tab → `opened` mismatch; `disabled` removed → "to have property \"disabled\" with value true"; empty state removed → "Unable to find … Open a file or pick a worktree…" · green after restore
- Gate: `cargo fmt --check`, `cargo clippy --all-targets -D warnings`, `cargo test` (60 pass), `pnpm typecheck`, `pnpm lint`, `pnpm test` (25 pass).
- No defects found; no fix commits.
- Not verified: the scheduling wiring in `git_status/mod.rs` (`RegistryChanged` / `WorktreeChanged` listeners, spawning off the main thread) has no test, only `Schedule` does; the real-app visual check from Mission 2 is still open.
