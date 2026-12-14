# Git status

**Interface:**
- Resource `gitStatus` (`git_status_get`, `GitStatusChanged`): `{ revision, worktrees }`, one `GitStatus { project, worktree, revision, checked, status, operation, commits }` per computed Worktree. The UI folds one Worktree per event, dropping a status older than the one it holds, and reads it through the Registry (a Worktree that left it may linger).
- `git_status_refresh` recomputes every known Worktree; answers arrive as events.
- `git_status::setup(app)` after `registry::setup` and `worktree_watch::setup`: computes every Worktree at launch, each one new to the Registry (`RegistryChanged`) and each one a `WorktreeChanged` names.

Invariants:
- One schedule (`schedule.rs`): at most 4 Worktrees computed at once, one run per Worktree plus one queued; extra requests fold into the queued run. A failed run keeps the last status.
- A Missing project's Worktrees have no status. Never fetches.
- Untracked text files carry their line count as `lines.added`, read through Worktree files.

**Files:**
- `src-tauri/src/git_status/` — `mod.rs` commands, compute and event; `schedule.rs` the run limit
- `src/core/git-status.ts` — the `gitStatus` resource

**Callers never:** call `Repository::status`, `operation` or `log` outside `git_status/` (a second status would run git beside the schedule); compute a Worktree's status in the UI from anything but `gitStatus`.
**Check:** `grep -rnE '\.(status|operation|log)\([^)]' src-tauri/src | grep -vE '^src-tauri/src/(git|git_status)/'`
**Status:** settled
