# Search

**Interface:**
- The search state (**Spotlight** open, query, names-only, toggles, **Search scope**) lives in the **Window view**, changed by `window_view_set_search(changes)`. `search` reacts to `WindowViewChanged` (an unchanged plan keeps its run), `WorktreeChanged` and `RegistryChanged`; no write command.
- Results: Window resource `searchResults` (`search_results` + `SearchPatch` to the Window). A patch is `{ revision, run, seq, reset, ops }`, ops `upsert` · `remove` · `status`.
- `SearchEntry` is `name { key, project, path, worktrees, positions, score }`, `content { key, project, path, worktrees, hits }` or `unlisted { key, project, worktree, message }` (a listing failed). A hit `{ line, text, ranges }`: a trimmed snippet.
- `Status` is `idle` · `running { files }` · `done { capped }` · `invalidQuery { message }`.
- Offsets to the UI are UTF-16 units.
- `search_in_lines(lines, query)` → `found { matches }` · `invalidQuery`, over a view's lines; every Find uses it.
- Pure, Tauri-free: `engine::scan`, `rescan`; `Held::replace` / `retain` patch within caps.

Invariants:
- A new search state cancels the running scan before the next starts; within a run, patches arrive in `seq` order, `reset` first.
- Runs only while the Spotlight is open and the query not blank. The scope is the Window's `shown` set (Missing skipped); a hidden or removed scope falls back to all (`WindowView::resolve`). A Worktree scope searches its whole Project; the UI filters.
- Files come from `Repository::files` through `worktree_files::listed`, read only through `worktree_files::open` with `search_reader`. Binary files drop their hits; caps 1000 hits per file, 20000 total, 500 names. Names rank by score across Projects; one under 45% of the best (`engine::near_best`) is dropped, live re-scans too.
- One name entry per Project and path; a content entry groups the copies whose bytes are identical (xxh3-128).
- `WorktreeChanged` re-scans only its paths (after a running scan); a rescan batch or `.gitignore` restarts. Fewer Worktrees: entries dropped in place.
- A bad pattern is a `status`, not an error. Results are never stored.

**Files:**
- `src-tauri/src/search/` — runs per Window, engine, matchers (grep crates, `nucleo-matcher`), commands and events
- `src/search/` — the Spotlight; `rows.ts` orders results and keeps a snippet's match in view
**Adapters:** `WorktreeFiles` source in the app; `MemSource` in tests.
**Callers never:** match file contents or names outside `search/`; call `grep_*::Searcher::search_path` or `search_file`; import `grep_*` or `nucleo_matcher` outside `src-tauri/src/search/`.
**Check:** `grep -rnE 'grep_(searcher|regex|matcher)|nucleo_matcher|search_path\(|search_file\(' src-tauri/src | grep -v '^src-tauri/src/search/'`
**Status:** settled
**Decision:** see ADR-0001
