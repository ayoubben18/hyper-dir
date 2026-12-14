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

## Actual — 2026-12-14, after review + doc sync (84608bb..2d6b1da)

```
Search (core)             [NEW]        search/{mod,engine,matcher,runs,held,live,source}.rs
                          + setup · search_results · search_in_lines · SearchPatch · SearchEntry · …
                          ▲ called by  Core bridge (searchResults · useFoundInLines)
                          └ now uses   Worktree files · Window view (WindowViewChanged)
                                       · File watcher (WorktreeChanged) · Registry (RegistryChanged)
                          → runs one search per Window over its shown Worktrees on a plain thread,
                            groups identical copies across Worktrees by hash, streams the held
                            results as seq-ordered patches, restarts when the Window's plan changes,
                            and after a run settles re-scans only the paths a Worktree change names
        │
Search panel (UI)         [NEW]        search/{search-panel.tsx,rows.ts,search.css}
                          + SearchPanel
                          ▲ called by  Shell (UI)
                          └ now uses   Core bridge · Reader (askFind · Toggles · VirtualRows) · Shell parts
                          → the Search panel: debounced field, toggles, scope chips, virtualized
                            results grouped by Project with "identical in" lines; a hit opens the
                            file and fills Find in file
        │
Core bridge               [extended]   core/search.ts · core/index.ts · bindings.ts (generated)
                          + searchResults · useFoundInLines · SearchResults · SearchEntry · Query · …
                          ▲ called by  Search panel · Reader (UI) · Shell (UI)
                          └ now uses   Search (core)
                          → a searchResults resource that folds SearchPatch by run and seq (reset,
                            upsert, remove, status), and a hook that asks the core for match ranges
        │
Reader (UI)               [extended]   find/{asked.ts,find-bar.tsx,rendered.ts} · code-view.tsx · split.tsx
                          + askFind · useAskedFind · findKey · Toggles · NO_QUERY
                          − findInLines · Match
                          └ now uses   Core bridge (useFoundInLines)
                          → Find in file asks the core (search_in_lines) for ranges in code and
                            rendered Markdown, gains Regex, Match case, Whole word, and is filled
                            from a search result through askFind
        │
Window view (core)        [touched]    window_view/{view,mod}.rs
                          + window_view_set_search · views · Search · SearchScope · SearchChanges
                          ▲ called by  Search (core)
                          → stores each Window's search (open, query, toggles, scope, collapsed),
                            merges partial changes, and falls a hidden or removed scope back to all
        │
Worktree files (core)     [touched]    worktree_files/{confine,file,mod}.rs
                          + listed · open · Opened
                          ▲ called by  Search (core)
                          └ now uses   Git seam (Repository::files)
                          → lists a Worktree's git-known files confined to its root (symlinks out,
                            .git and duplicates dropped) and opens each as a capped reader
        │
Menu (core)               [touched]    menu.rs
                          + MenuRequested · MenuAction
                          − SettingsRequested · NewWindowRequested
                          → every menu action travels as one MenuRequested to the focused Window;
                            Edit gains Search All, Search in Project and Go to File
        │
Git seam                  [touched]    git/mod.rs
                          + Repository::files
                          ▲ called by  Worktree files
                          → lists a Worktree's tracked and non-ignored untracked files via ls-files
        │
Shell (UI)                [touched]    shell.tsx · panels.tsx · modes.ts
                          → one menuRequested listener maps ⌘⇧F, ⌘⌥F, ⌘P to search scopes, the
                            Search mode renders the panel, and search.open follows the panel

also touched: Cargo.toml / Cargo.lock (grep-searcher · grep-regex · grep-matcher · nucleo-matcher · xxhash-rust) · bridge.rs · lib.rs · 5 UI test fixtures (Files, Git, Shell panels: the view's `search`) · CONTEXT.md · tech-stack.md · 5 seam docs · tracker + review.md
```

## Drift — planned vs actual

| Module | Planned | Actual | |
|---|---|---|---|
| Search (core) | `[NEW]` | `[NEW]` | as planned; M3 split it further (`held.rs`, `live.rs`), and it reaches the Git seam only through Worktree files |
| Search panel (UI) | `[NEW]` | `[NEW]` | as planned; the `searchResults` resource the plan put here landed in Core bridge |
| Core bridge | `[extended]` | `[extended]` | as planned in verdict, but the predicted `+ fold` was never new: it existed at base and M1 left it unchanged; the extension is `core/search.ts` |
| Reader (UI) | `[touched]` | `[extended]` | **escalated** — M2 added `find/asked.ts` and deleted `find/match.ts`; matching moved out of the UI into `search_in_lines` |
| Window view (core) | `[touched]` | `[touched]` | as planned |
| Worktree files (core) | `[extended]` | `[touched]` | lighter — `listed` and `open` landed inside the existing `confine.rs` and `file.rs`, no new file |
| Menu (core) | `[rewritten]` | `[touched]` | lighter — 63 added / 24 removed; M1 also removed `NewWindowRequested`, which the plan did not name |
| Git seam | `[touched]` | `[touched]` | as planned |
| Shell (UI) | `[touched]` | `[touched]` | as planned |
| Files panel · Git panel (UI) | — | fixtures only | **unplanned, tests only** — M2 added the view's `search` to their test fixtures; no product code changed |

**Read**: the task landed where it was planned and reached no new module in product code. The real shift is
in the Reader: Find in file no longer matches in the UI, so its `findInLines` is gone and the core owns
matching for both search and Find. That was in the plan's sentence but under-read as `[touched]`. Every
Window view change now drags five UI test fixtures along; a shared fixture builder would stop that.
