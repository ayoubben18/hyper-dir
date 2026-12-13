# Change Map: Cross-project search

## Planned — 2026-12-13, at task creation
_Predicted from missions 1–3. Not edited afterwards; drift is measured against it._

```
Search (core)             [NEW]        M2 · M3
                          + search_results · search_in_lines · SearchPatch · engine::scan · Source
                          └ will use   Worktree files · Git seam (files) · Window view (WindowViewChanged)
                                       · worktree_watch (WorktreeChanged) · Registry (RegistryChanged)
                          ▲ will be called by  Search panel · Reader (Find in file)
                          → runs one search per Window over its shown Worktrees, streams grouped hits
                            as patches, cancels on a new query and patches changed files live
        │
Search panel (UI)         [NEW]        M2
                          + src/search/ · searchResults resource
                          └ will use   Core bridge (fold) · Window view (window_view_set_search) · Reader (open target)
                          → the Search panel: field, toggles, scope chips, grouped results, opening at a line
        │
Worktree files (core)     [extended]   M1
                          + listed · open · Opened
                          ▲ will be called by  Search (core)
                          → hands out a Worktree's git-listed files, confined, as capped readers
        │
Core bridge               [extended]   M1
                          + fold
                          → a resource can merge a patch into what the UI holds instead of replacing it
        │
Window view (core)        [touched]    M2
                          + window_view_set_search
                          → stores each Window's search state and restores it on relaunch
        │
Git seam                  [touched]    M1
                          + Repository::files
                          → lists a Worktree's tracked and untracked, not ignored, files
        │
Menu (core)               [rewritten]  M1 · M2
                          + MenuRequested
                          − SettingsRequested
                          → one event carries every menu action to the focused Window; Edit › Find
                            gains the three search items
        │
Reader (UI)               [touched]    M2
                          → Find in file asks the core for match ranges and gains Regex, Match case,
                            Whole word; opening from search fills it
        │
Shell (UI)                [touched]    M1 · M2
                          → the Search placeholder gives way to the panel; ⌘⇧F, ⌘⌥F, ⌘P open it;
                            menu actions arrive through one listener

also planned: Cargo.toml / Cargo.lock (grep crates, nucleo-matcher, xxhash-rust xxh3) · bridge.rs · bindings.ts (generated) · tech-stack.md
```
