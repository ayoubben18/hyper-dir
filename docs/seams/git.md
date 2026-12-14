# Git

**Interface:**
- `Repository::discover(path)` resolves any folder in a repository to its **Main worktree**; `main_worktree()` (canonical), `worktrees()`. `locate(path)` also keeps that run's `worktrees`, the folder's `worktree` and `Place`.
- `Worktree { path, head: Head::Branch { name } | Head::Detached { sha }, locked, main }`; prunable ones left out.
- `layout()`: the canonical git dirs; `contains(path)`, `classify(path) -> Option<GitChange>` (`Head`, `Worktree`, `Refs`, `WorktreeList`, `Excludes`).
- `ignored(worktree, paths)`: relative paths git's ignore rules exclude (never a tracked file or its folder); `files(worktree)`: tracked and unignored files, once each.
- `status(worktree) -> WorktreeStatus { head, upstream: Option<Upstream { name, ahead, behind }>, changes, total }`: each `Change { path, from, letter, lines, staged, unstaged }`, a side `{ letter, lines }`; letters `M A D R ? U`; `lines` against HEAD, `None` for binary, untracked, conflicted; at most 5 000 listed.
- `diff(worktree, path, from, against) -> Option<Diff { letter, from, hunks, binary, mode, submodule }>`: `against` `all` (HEAD → working tree) · `staged` · `notStaged`; `-U0` hunks; `None` when git lists no change (untracked too). `from` pairs a staged rename; unmerged is HEAD → working tree, `U`.
- `blob(worktree, Rev::Head | Rev::Index, path) -> Option<Blob>`: stored `Bytes`, or `TooLarge { size }` over `content::limit` (checked before reading).
- `operation(worktree)`: `merging`, `rebasing { step, total }`, `cherryPicking`, `reverting`; `log(worktree, n) -> Vec<Commit { sha, subject, time, unpushed }>` (Unix seconds; `unpushed` needs an Upstream).

Invariants:
- Read-only: no method writes to a repository; every run sets `GIT_OPTIONAL_LOCKS=0`.
- A repository's config never runs a command: fsmonitor and filter drivers off (`run.rs`), `git diff` with `--no-ext-diff --no-textconv`, no blob textconv; `--ignore-submodules=dirty`, so nothing runs under a submodule's config.
- Non-interactive: `LC_ALL=C`, no pager or prompts.
- Error kinds: `gitMissing`, `notARepository`, `bareRepository`, `folderMissing`, `gitFailed` (git's stderr, or a timeout).
- `Worktree`, `Head`, `Against` are stored: new fields take serde defaults, none is renamed.
- Calls block until git exits (20 s timeout): run them off the main thread, never inside `Store::update`.

**Files:**
- `src-tauri/src/git/` — process runner (`run.rs`), porcelain and diff parsers, `Repository`, `Worktree`, `Layout`
- `src-tauri/src/git/fixtures.rs` — `#[cfg(test)]` temp repositories for every core test needing git
**Callers never:** spawn `git` or parse git output outside `src-tauri/src/git/`; link a git library (ADR-0001: the `git` CLI).
**Exceptions:** `src-tauri/resources/hd` (outside the app) runs `git rev-parse` as an advisory pre-check; `discover` decides.
**Check:** `grep -rnE 'Command::new\("git"\)|"--porcelain' src-tauri/src | grep -v '^src-tauri/src/git/'`
**Status:** settled
**Decision:** see ADR-0001
