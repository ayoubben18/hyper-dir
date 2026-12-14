# Post-Implementation Review: Worktree watching
**Reviewed**: 2026-12-13   **Scope**: missions 1–2 + protect / commits d7c5b4f..3dd07f6

## Applied — safe fixes ✅
None.

## Open — need your judgment ⬜
### ✅ [cleaner-architecture] Batch decisions are not testable through an interface
- **Files**: `src-tauri/src/worktree_watch/mod.rs` (`Worker`: `on_worktree_batch`, `on_git_dir_batch`, `owner`, `emit`, `refresh`)
- **Why it matters**: deciding what a batch means (deepest-Worktree attribution, git-dir classification, the rescan threshold, when to refresh) and acting on it (emit, `registry::refresh`) share one `AppHandle`-bound struct, so the module's riskiest logic has no test; `## Protected` lists it as not verified.
- **Suggested change**: have the batch handlers return an outcome (`events`, `refresh`) and keep the emit and refresh in a thin loop; then test nested Worktrees, a linked HEAD refresh and the threshold directly.
- **Resolved** in 0282445: `worktree_watch/batches.rs` (`Projects::on_batch -> Outcome`, no `Watch`, no `AppHandle`), tested in-process; the worker emits, refreshes and holds the watches.

### ✅ [cleaner-architecture] The ignored-folder cache is cleared from three places
- **Files**: `src-tauri/src/worktree_watch/mod.rs` (`.gitignore` branch in `on_worktree_batch`, `GitChange::Excludes` in `note_git_path`, `flag_worktree`; read in `unignored`)
- **Why it matters**: "cleared when ignore rules or the index move" is one invariant spread over two `impl`s; a missed trigger hides real changes silently.
- **Suggested change**: a small `IgnoreFilter` on `WatchedWorktree` owning `filter(...)` (today's `unignored` plus the `.gitignore` check) and `forget()`; extend UC3 with "a `.gitignore` edit brings a cached folder's files back".
- **Resolved** in 0282445: `worktree_watch/ignore.rs` `IgnoreFilter` alone forgets (`filter` on a `.gitignore`, `note(GitChange)`); test `a_gitignore_edit_or_a_moved_index_brings_a_cached_folders_files_back`.

## Clean lenses
- slop-defender: no findings. Checked: full diff of `watch/`, `worktree_watch/`, `git/`, `registry/`, `themes/`, `lib.rs`, `bridge.rs`, bindings.
- reusability-inspector: no findings. Checked: every Placement line honoured; no new dependency.

## Checked, dropped
- [slop-defender] re-lookups with `let … else { return; }` in `on_worktree_batch` — forced by the borrow of `self.owner`, cheap.
- [cleaner-architecture] `run::query` ties stdin to "exit 1 is an answer" — one caller, documented.
- [cleaner-architecture] `Watched` covers present and Missing projects with `Option`s — `Origin` routes them apart; cosmetic.
- [reusability-inspector] `open_error` vs `git::canonical_folder` — different semantics, two lines.
- [reusability-inspector] `TempDir` lives in `git::fixtures` — deliberate, keeps git spawns inside `git/`.
- [all] `WorktreeWatchState::follow` has no caller — by design (first caller: window_view, a later task).

## Architecture sync
Applied (commit `docs(worktree-watching): sync architecture docs`): File watcher seam → settled (Check prints nothing; Themes and worktree_watch both go through it); its can't-start invariant; Git seam Files (`layout.rs`, `fixtures.rs`); tech-stack Testing exemplar; Theme tokens Files wording.

### ✅ Core bridge coupling rule vs `registry::refresh`
- **Doc**: `docs/seams/core-bridge.md`, the `setup(app)` paragraph says a module reacts to another "through that module's event … never by calling its internals".
- **Why it matters**: `worktree_watch` calls the Registry's `pub fn refresh(app, Refresh::Project(..))` directly, as the task's Placement planned. The rule doesn't say public functions are allowed.
- **Suggested change**: "reacts to another module through its event (`SettingsChanged::listen_any`) or its `pub` functions (`registry::refresh`), never its internals" — or route the refresh through an event. Route to `/update-architecture`.
- **Decided** in 0282445: the seam doc allows a module's `pub` functions (`registry::refresh`); an event would add indirection for one caller.

## PR review
PR #5. Seams: 1 finding (applied). Rules: clean. Security: 1 finding (applied).

Applied ✅ (commit `refactor(worktree-watching): PR review fixes`):
- [security] `git check-ignore` reads the index, which runs a repository's `core.fsmonitor` command; every watched file change could run code from a crafted `.git/config`. Every git run now passes `-c core.fsmonitor=false` (`git/run.rs`), with a regression test (`a_repositorys_fsmonitor_command_never_runs`: red without the flag, green with it).
- [seams] `docs/seams/git.md` now lists `layout.common()` and `layout.contains(path)`, which `worktree_watch` uses.

No new open findings; the open items above were resolved in 0282445.

## PR review (#20, review fixes)
Seams 0 · Rules 1 · Security 0.

### ✅ [rules] `Projects` exposes its map; the worker keeps two maps in step
- **Where**: `worktree_watch/batches.rs` (`Projects(pub HashMap<…>)`), `worktree_watch/mod.rs` (`reconcile`, `arm`: `armed` beside `projects.0`, `watched: watch.is_some()`)
- **Why it matters**: "armed, and which Worktrees have a live watch" lives in both `Armed.worktrees` and `TrackedWorktree.watched`; an edit that drops one map's entry and not the other leaves stale `watched` roots that `owner` still credits, losing events silently.
- **Suggested change**: make the field private and give `Projects` `track` / `forget` / `retain_registered`, or have one function build `Armed` and `Tracked` from the same watch results.
- **Resolved** in b853284: `Projects<W>` is private and holds each Worktree's handle itself (`watched` is `watch.is_some()`); the `Armed` map is gone. Test `a_worktree_owns_its_paths_exactly_while_its_project_holds_its_handle`.

## PR review (#25, debouncer without file-id cache)
PR review: clean. Seams 0 · Rules 0 · Security 0.
