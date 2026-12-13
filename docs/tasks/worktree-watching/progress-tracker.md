# Task: Worktree watching

**Status**: Completed
**Type**: Backend
**Created**: 2026-12-13
**Roadmap**: mac-daily-driver (depends on project-registry)

## Problem
Nothing in the app notices changes on disk: Worktrees are refreshed only at launch and on Refresh, and the coming tree, git status and open files would have nothing to react to.

## Outcome
Every registered Worktree is watched, and one `WorktreeChanged` event tells every Window which files changed and whether git state moved. New, removed and missing Worktrees and Projects show up in the Registry on their own.

## Constraints / Notes
- Event: `WorktreeChanged { project, worktree, files, git, rescan }`, to every Window. `files` are relative to the Worktree. Over ~1000 paths, or when the OS dropped events, `rescan: true` and `files` is empty.
- Every registered Project is watched, hidden or not (Window views come later).
- Files: recursive on each Worktree, gitignored paths dropped by git's own rules (`git check-ignore`; tracked files are never ignored). A path is attributed to the deepest Worktree containing it, since linked Worktrees can sit inside the Main worktree.
- Followed paths: `follow(window, worktree, paths)`, a Rust function on `worktree_watch`'s State (no command), sets that Window's followed ignored paths for that Worktree (replaces the previous set); ignored-but-followed paths are sent. Sets are unioned across Windows, keyed by Window label, and dropped when a Window is destroyed. First caller: file-reader's core `window_view` module (amended 2026-12-13 from a `worktree_watch_follow` command).
- Git dir: `HEAD`, `index`, `refs/`, `packed-refs`, `worktrees/`, plus `MERGE_HEAD`, `REBASE_HEAD`, `rebase-merge/`, `rebase-apply/`, `CHERRY_PICK_HEAD`. `objects/` and `logs/` are ignored. Per-worktree files (`worktrees/<name>/HEAD`, `index`) flag only that Worktree; common refs flag every Worktree of the Project.
- A change under `worktrees/` refreshes that Project's Worktrees (Registry saved, `RegistryChanged`), then the watch set follows the Registry.
- A watched Main worktree that disappears → that Project refreshed (marked missing), its watches dropped, its parent folder watched (`Depth::Folder`); the folder returning → refreshed and re-armed.
- A Worktree whose watch can't start is still listed and readable, without live events (as Themes today).
- One debounce window (~100 ms) for every watch; Themes moves from 200 ms.
- Outside the blast radius: `registry/mod.rs` `off_main` may want to be shared once a third module needs blocking work off the main thread.

## Architecture
Fit, plus one new seam. The current shape holds the feature: feature modules own their state, react to each other through events (`RegistryChanged::listen_any`), and git goes through `git::Repository`. What is missing is a shared file watcher: Themes owns a private `notify` debouncer inline, and a second one per Worktree would be the "second path" the code rules forbid. Target: a `watch` module (seam: `docs/seams/file-watcher.md`) owning the only OS watcher; Themes and a new `worktree_watch` feature module hold `Watch` handles. `worktree_watch` follows the Registry through `RegistryChanged`, asks the Git seam for the git-dir layout and ignored paths, asks the Registry to refresh one Project, and emits `WorktreeChanged`. The Registry's "never refreshed automatically" becomes "refreshed when git's worktree list or the folder changes". Unlocks: file-reader and git-status consume one stream; always-on can rely on state staying current without a Refresh button.

## Placement
- one OS watcher, routing, rescan → introduce `src-tauri/src/watch/` (seam `docs/seams/file-watcher.md`, design A), over the installed `notify-debouncer-full@=0.8.0` (checked 2026-12-13, see ## Adopt or Build)
- Themes folder watching → migrate `src-tauri/src/themes/mod.rs` onto the watch seam; delete its own debouncer (mission 1)
- git-dir layout and classifying a git-dir path → extend the Git seam: `Repository::layout()` (`git rev-parse --git-common-dir` / per-worktree git dirs) with `Layout::classify(path)` → which Worktrees' git state moved, or a worktree-list change
- gitignore matching → extend the Git seam: `Repository::ignored(worktree, paths)` over `git check-ignore --stdin -z` (checked 2026-12-13); the ignored-folder cache lives in `worktree_watch`, cleared when an ignore file changes
- refresh one Project → extend the Registry: `refresh` takes which Projects to refresh (`All` at launch and on `registry_refresh`, one path from worktree_watch)
- watch set, path attribution, followed paths (`follow` on its State), `WorktreeChanged` → introduce feature module `src-tauri/src/worktree_watch/` behind the Core bridge (one more event in `bridge.rs`; extend)
- UI → reuse: the Projects panel already re-renders on `RegistryChanged`; no new hook until file-reader

## Adopt or Build
Checked 2026-12-13.

| Piece | Verdict | Library | Why |
| --- | --- | --- | --- |
| gitignore matching | build on the Git seam | none: `git check-ignore --stdin -z` | git's exact rules (nested files, `info/exclude`, `core.excludesFile`); tracked files never ignored (spike: committed `dist/keep.js` under ignored `dist/` passed); 2000 paths in 13 ms; nothing to reload |
| ↳ | lost | ignore 0.4.35 | healthy (released 2026-11-22, 66M recent, MSRV 1.88, no advisories), but no public API for matching one path against nested ignore files; would drop tracked files matching a pattern |
| file watching | covered, healthy | notify-debouncer-full 0.8.0 / notify 9.0.0 (installed) | released 2026-11-21, human commits 2026-12-09, 72M recent, MSRV 1.91, no advisories |

## Missions
- [x] Mission 1: File watcher seam — one shared watcher, Themes migrated onto it — verify: build
  - `src-tauri/src/watch/`: `Watcher` (managed, one debouncer, ~100 ms), `watch(path, Depth, on_batch) -> CoreResult<Watch>`, `Batch { paths, rescan }`, routing to every watch containing a path, drop stops the watch, a missing path fails as `folderMissing`
  - `watch::setup` in `lib.rs` before `settings::setup`
  - Themes holds a `Watch` on its folder (`Depth::Folder`); its own debouncer and `notify` imports deleted
  - seam Check prints nothing
- [x] Mission 2: Worktree watching end to end — verify: build
  - Git seam: `Repository::layout()` + `Layout::classify(path)`; `Repository::ignored(worktree, paths)`
  - Registry: `refresh` for all Projects or one; module doc updated (refreshed on worktree-list and folder changes)
  - `src-tauri/src/worktree_watch/`: follows `RegistryChanged` to keep one `Watch` per Worktree, one on each Project's git common dir when it is outside the Main worktree, and a parent-folder watch per Missing project; attributes paths to the deepest Worktree; drops ignored paths (cache + `ignored`) unless followed; classifies git-dir paths; refreshes a Project on worktree-list or folder changes; emits `WorktreeChanged` (rescan over ~1000 paths or on `Batch.rescan`)
  - `follow(window, worktree, paths)` on the module's State, keyed by Window label, released on `WindowEvent::Destroyed`
  - `bridge.rs`: event; `pnpm bindings`
  - docs: tech-stack Entry Points (event), Constraints (watching)

## Mission Summaries
### Mission 1: File watcher seam — one shared watcher, Themes migrated onto it
- Built `src-tauri/src/watch/mod.rs`: managed `Watcher` (one `notify-debouncer-full` debouncer, 100 ms), `Watcher::watch(path, Depth, on_batch) -> CoreResult<Watch>`, `Batch { paths, rescan }`, `Depth::{Recursive, Folder}`, `setup`. Paths are canonicalized (missing → `folderMissing`); each OS path is watched once, recursive if any `Watch` on it is, and downgraded or unwatched as `Watch`es drop. Routing dedups each window's paths and gives every route the ones it contains; rescan events and errors flag the routes they touch (all routes when pathless). A route whose own path vanished gets that batch, then nothing. Callbacks run after the routing lock is released.
- Themes holds a `Watch` (`Depth::Folder`) on its folder; its debouncer and `notify` imports are gone; 200 ms → 100 ms. If the watcher can't start, `setup` still manages a `Watcher` whose `watch` fails, and Themes reads files only at launch.
- Files: `src-tauri/src/watch/mod.rs` (new), `src-tauri/src/themes/mod.rs`, `src-tauri/src/lib.rs` (`watch::setup` before `settings::setup`).
- Shortcut: `Batch` carries `#[expect(dead_code)]` until worktree_watch reads its fields (Mission 2 removes it; the expect fails once they are read).
- Verify: `cargo fmt --check` clean; `cargo clippy --all-targets -- -D warnings` clean; `cargo test` 26 passed (incl. `committed_bindings_are_current`); seam Check grep prints nothing.
### Mission 2: Worktree watching end to end
- Git seam: `Repository::layout() -> Layout` (`rev-parse --path-format=absolute --git-common-dir`, `--git-dir` per linked Worktree, canonical) with `Layout::common()`, `contains(path)`, `classify(path) -> Option<GitChange>` (`Head(worktree)`, `Worktree(worktree)`, `Refs`, `WorktreeList`, `Excludes`); `Repository::ignored(worktree, paths)` over `check-ignore --stdin -z` (no `--no-index`). `run.rs` gained `query(folder, args, input)`: stdin fed on its own thread, exit 1 is an empty answer.
- Registry: `pub fn refresh(app, Refresh::All | Refresh::Project(&Path))`, `RegistryState::current()`, `Project` exported; module doc says when it refreshes.
- `src-tauri/src/worktree_watch/mod.rs`: `setup(app)` (after `registry::setup`), `WorktreeChanged`, `WorktreeWatchState::follow(window, worktree, paths)`. A worker thread takes `RegistryChanged` payloads and batches over one channel, so git never runs on the watcher thread. Re-arms a Project only when its `missing` flag or Worktree paths change (keeping live Worktree watches). Paths go to the deepest watched Worktree root across all Projects; git-dir paths are classified; `.git` paths otherwise dropped. A vanished root, a HEAD, a worktree-list change or a rescan refreshes the Project; a Missing project's parent folder returning does too. `follow` registers a `WindowEvent::Destroyed` handler on a Window's first call.
- Ignored-folder cache: each query also asks about the files' folders; a folder git reports ignored holds no tracked file (git never reports such a folder), so it is cached. Cleared on a `.gitignore` change in the Worktree, on `info/exclude`, and when that Worktree's index or HEAD moves (tracking can change).
- Decisions: a HEAD change also refreshes the Project, so the Registry's branch stays current; `rescan` implies `git: true` only when the OS dropped events; the ~1000 cap counts files left after the ignore filter (a build writing thousands of ignored files stays quiet, and caches its folder); if `check-ignore` fails (e.g. a path in a submodule) every file is sent.
- Shortcuts: `follow` carries `#[expect(dead_code)]` until file-reader's `window_view` calls it; a Missing project whose parent folder is also gone has no watch (Refresh still works); `Batch`'s `#[expect(dead_code)]` is removed.
- Files: `src-tauri/src/git/{mod.rs,run.rs,layout.rs}`, `src-tauri/src/registry/mod.rs`, `src-tauri/src/worktree_watch/mod.rs` (new), `src-tauri/src/watch/mod.rs`, `src-tauri/src/lib.rs`, `src-tauri/src/bridge.rs`, `src/core/bindings.ts`, `docs/architecture/tech-stack.md`, `docs/seams/git.md`.
- Verify: `pnpm bindings` regenerated; `cargo fmt --check` clean; `cargo clippy --all-targets -- -D warnings` clean; `cargo test` 30 passed (new: `classify` units, `layout` and `ignored` on real git, incl. a tracked file under an ignored folder); `pnpm typecheck && pnpm lint && pnpm test` green (14); both seam Check greps print nothing; `check-docs` 0 failing. Not run: the GUI app.

## Protected
- UC1 Overlapping watches each get their share (Folder = direct children only), and a dropped `Watch` gets nothing → File watcher seam · `src-tauri/src/watch/mod.rs` (real OS watcher, through `Watcher::watch`)
  red: Folder routed like Recursive → "a Folder watch got a file two levels down"; Drop kept the route → "a dropped Watch still got a batch" · green after restore
- UC2 Watching a missing path fails as `folderMissing` → File watcher seam · `src-tauri/src/watch/mod.rs`
  red: NotFound mapped to `io` → `assertion failed: matches!(error.kind, CoreErrorKind::FolderMissing)` · green after restore
- UC3 Gitignored files are left out of `WorktreeChanged` unless tracked or followed by a Window → `worktree_watch` (`unignored`, real git) · `src-tauri/src/worktree_watch/mod.rs`
  red: following disabled → `build.log` dropped; ignore filter removed → `dist/out.js`, `x.log` kept · green after restore
- Already protected by Mission 2: `Repository::layout` / `Layout::classify`, `Repository::ignored` (tracked file under an ignored folder) · `src-tauri/src/git/`
- Seam change for tests: `watch::setup` now calls `Watcher::start()` so the seam is testable without an `AppHandle`; git test fixtures moved to `git::fixtures` (cfg(test)) and are shared, keeping `git` spawns inside `src/git/`.
- Not verified: the Worker's deepest-Worktree attribution, Registry refresh on worktree-list / folder changes and the emit itself need an `AppHandle` (no Tauri mock runtime in the project); the GUI app was not launched.
