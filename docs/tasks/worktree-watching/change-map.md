# Change Map: Worktree watching

## Planned — 2026-12-13, at task creation
_Predicted from missions 1–2. Not edited afterwards; drift is measured against it._

```
File watcher (core)       [NEW]        M1
                          + Watcher · Watch · Batch · Depth
                          ▲ will be called by  Theme catalog (core) · Worktree watch (core)
                          → owns the app's only OS watcher and debouncer, and routes each batch of
                            changed paths to every Watch whose path contains it
        │
Worktree watch (core)     [NEW]        M2
                          + WorktreeChanged · worktree_watch_follow
                          └ will use   File watcher · Git seam · Registry · Core bridge (core)
                          → keeps a Watch per Worktree in step with the Registry, drops ignored paths
                            unless a Window follows them, and emits one change stream to every Window
        │
Git seam                  [extended]   M2
                          + Repository::layout · Layout::classify · Repository::ignored
                          ▲ will be called by  Worktree watch (core)
                          → knows where a Repository's git dirs are, which Worktrees a git-dir change
                            affects, and which paths git ignores
        │
Registry (core)           [extended]   M2
                          ▲ will be called by  Worktree watch (core)
                          → refreshes one Project on demand, not only all of them at launch or on Refresh
        │
Theme catalog (core)      [touched]    M1
                          − its own notify debouncer
                          └ will use   File watcher
                          → holds a Watch on the themes folder instead of running its own watcher
        │
Core bridge (core)        [touched]    M2
                          → registers WorktreeChanged and worktree_watch_follow
        │
App runtime               [touched]    M1
                          → sets up the File watcher before every feature module

also planned: generated bindings.ts · tech-stack.md · seam doc file-watcher.md
```

## Actual — 2026-12-13, after review + doc sync (d7c5b4f..0e5581e)

```
File watcher (core)       [NEW]        watch/mod.rs
                          + setup · Watcher::watch · Watch · Batch · Depth
                          ▲ called by  Theme catalog (core) · Worktree watch (core)
                          → owns the app's only OS watcher and 100 ms debouncer; routes each batch
                            to every Watch containing its paths, and degrades to failing watches
                            when the OS watcher can't start
        │
Worktree watch (core)     [NEW]        worktree_watch/mod.rs
                          + setup · WorktreeChanged · WorktreeWatchState::follow
                          └ now uses   File watcher · Git seam · Registry · Core bridge (core)
                          → keeps a Watch per Worktree (plus external git dirs and Missing projects'
                            parent folders) in step with the Registry on one worker thread; drops
                            ignored files unless followed, refreshes a Project on worktree-list,
                            HEAD or folder changes, and emits WorktreeChanged
        │
Git seam                  [extended]   layout.rs · run.rs · mod.rs · fixtures.rs
                          + Repository::layout · Layout::classify · Repository::ignored · GitChange
                          ▲ called by  Worktree watch (core)
                          → knows a Repository's git dirs and what a git-dir change affects, answers
                            which paths git ignores (check-ignore over stdin), and now hosts the
                            shared git test fixtures
        │
Registry (core)           [touched]    registry/mod.rs
                          + refresh · Refresh · RegistryState::current
                          ▲ called by  Worktree watch (core)
                          → refreshes all Projects or one, on demand from Worktree watch
        │
Theme catalog (core)      [reduced]    themes/mod.rs
                          − its own notify debouncer (ThemesWatcher)
                          └ now uses   File watcher
                          → holds a Folder Watch on the themes folder and reloads on any batch
        │
Core bridge (core)        [touched]    bridge.rs
                          → registers WorktreeChanged
        │
App runtime               [touched]    lib.rs
                          → sets up the File watcher first and Worktree watch after the Registry

also touched: generated bindings.ts · tech-stack.md · seam docs file-watcher.md, git.md, theme-tokens.md, index.md
```

## Drift — planned vs actual

| Module | Planned | Actual | |
|---|---|---|---|
| File watcher (core) | `[NEW]` | `[NEW]` | as planned |
| Worktree watch (core) | `[NEW]` | `[NEW]` | as planned; `worktree_watch_follow` command became the `follow` State function (tracker amended before the run) |
| Git seam | `[extended]` | `[extended]` | as planned, plus the shared `fixtures.rs` test module from the protect step |
| Registry (core) | `[extended]` | `[touched]` | lighter — one selector enum on `refresh`, no new file |
| Theme catalog (core) | `[touched]` | `[reduced]` | lighter — its debouncer moved behind the File watcher |
| Core bridge (core) | `[touched]` | `[touched]` | as planned, event only (no follow command) |
| App runtime | `[touched]` | `[touched]` | as planned |

**Read**: the task landed where it was planned; no unplanned modules. The planned command `worktree_watch_follow` was dropped by the tracker's own amendment, not by a mission.
