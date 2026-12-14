# Git

**Interface:**
- `git::Repository::discover(path) -> CoreResult<Repository>` resolves any folder in a repository (a subfolder, a linked worktree) to its **Main worktree**.
- `repo.main_worktree()` (canonical), `repo.worktrees()`.
- `Worktree { path, head: Head::Branch { name } | Head::Detached { sha }, locked, main }`; prunable ones left out.
- `repo.layout() -> CoreResult<Layout>`: the git dirs, canonical; `layout.common()`, `layout.contains(path)` (under any of its git dirs), `layout.classify(path) -> Option<GitChange>` (`Head(worktree)`, `Worktree(worktree)`, `Refs`, `WorktreeList`, `Excludes`).
- `repo.ignored(worktree, paths) -> CoreResult<Vec<PathBuf>>`: which relative paths git's ignore rules exclude (`check-ignore`; a tracked file, or a folder holding one, never is).
- `repo.files(worktree) -> CoreResult<Vec<PathBuf>>`: tracked and unignored files, relative, once each.
- `repo.status(worktree) -> CoreResult<WorktreeStatus { head, upstream: Option<Upstream { name, ahead, behind }>, changes, total }>`: each `Change { path, from (rename), letter, lines, staged, unstaged }`, a side `{ letter, lines }`; letters `M A D R ? U`; `lines { added, removed }` against HEAD, `None` for binary, untracked, conflicted; at most 5 000 listed, `total` exact.
- `repo.operation(worktree) -> CoreResult<Option<Operation>>`: `merging`, `rebasing { step, total }`, `cherryPicking`, `reverting`, from its own git dir.
- `repo.log(worktree, n) -> CoreResult<Vec<Commit { sha, subject, time, unpushed }>>`: `time` in Unix seconds, `unpushed` only with an Upstream.

Invariants:
- Read-only: no method writes to a repository, and every run sets `GIT_OPTIONAL_LOCKS=0`, so reading never takes the index lock.
- Runs are non-interactive (`LC_ALL=C`, no pager, no credential prompts) and time out.
- Errors are `CoreError` kinds: `gitMissing`, `notARepository`, `bareRepository`, `folderMissing`, `gitFailed` (with git's stderr, or a timeout).
- `Worktree` and `Head` are serialized (camelCase, `Head` tagged by `kind`), stored in `registry.json` and sent to the UI: a new field takes a serde default, and a field is never renamed.
- Calls block until git exits (20 s timeout); callers run them off the main thread and never inside `Store::update`.

**Files:**
- `src-tauri/src/git/` — process runner, porcelain parsers, `Repository`, `Worktree`, `Layout` (`layout.rs`)
- `src-tauri/src/git/fixtures.rs` — `#[cfg(test)]` temp folders and repositories, shared by every core test that needs git
**Callers never:** spawn `git` or parse git output outside `src-tauri/src/git/`; link a git library (ADR-0001: the `git` CLI).
**Exceptions:** `src-tauri/resources/hd` (outside the app) runs `git rev-parse` as an advisory pre-check only, to print "not a git repository" in the terminal; the core's `discover` is the verdict (it still refuses bare repositories the script passes).
**Check:** `grep -rnE 'Command::new\("git"\)|"--porcelain' src-tauri/src | grep -v '^src-tauri/src/git/'`
**Status:** settled
**Decision:** see ADR-0001
