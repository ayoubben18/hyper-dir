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
