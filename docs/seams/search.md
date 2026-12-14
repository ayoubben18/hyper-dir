# Search

**Interface:**
- The search state (panel open, query, names-only, regex, match case, whole word, **Search scope**, collapsed groups) lives in the **Window view**, changed by `window_view_set_search(changes)`. `search` reacts to `WindowViewChanged` (an unchanged plan keeps its run), `WorktreeChanged` and `RegistryChanged`; it has no write command.
- Results: Window resource `searchResults` (`search_results` + `SearchPatch`, `emit_to` the Window, read with `fold`). A patch is `{ revision, run, seq, reset, ops }`, ops `upsert(entry)` · `remove(key)` · `status`.
- `SearchEntry` is `name { key, project, path, worktrees, positions, score }`, `content { key, project, path, worktrees, hits }` or `unlisted { key, project, worktree, message }` (a listing failed). A hit `{ line, text, ranges }` is a trimmed snippet.
- `Status` is `idle` · `running { files }` · `done { capped }` · `invalidQuery { message }`.
- Offsets sent to the UI are UTF-16 code units.
- `search_in_lines(lines, query)` → `found { matches: [{ line, start, end }] }` · `invalidQuery`, over a view's lines (file lines, rendered blocks); every Find uses it.
- Engine: `engine::scan(source: &impl Source, plan, cancel, emit)`, pure; `Source` lists and opens files; `search_unit` searches one path's copies.

Invariants:
- A new search state cancels the running scan before the next one starts; within a run, patches arrive in `seq` order, `reset` first.
- Runs only while the panel is open and the query is not blank. The scope is the Window's `shown` set (Missing projects skipped); a hidden or removed scope falls back to all (`WindowView::resolve`). A Worktree scope searches its whole Project; the UI filters.
- Files come from `Repository::files` through `worktree_files::listed`, read only through `worktree_files::open` with `search_reader`. Binary files drop their hits; caps 1000 hits per file, 20000 total, 500 names.
- One name entry per Project and path; a content entry groups the copies whose bytes are identical (xxh3-128).
- `WorktreeChanged` re-scans only its paths and patches the entries in place.
- A bad pattern is a `status`, never an error. Results are never stored.

**Files:**
- `src-tauri/src/search/` — runs per Window, engine, matchers (grep crates, `nucleo-matcher`), commands and events
**Adapters:** `WorktreeFiles` source in the app; `MemSource` in tests.
**Callers never:** match file contents or names outside `search/`; call `grep_*::Searcher::search_path` or `search_file`; import `grep_*` or `nucleo_matcher` outside `src-tauri/src/search/`.
**Check:** `grep -rnE 'grep_(searcher|regex|matcher)|nucleo_matcher|search_path\(|search_file\(' src-tauri/src | grep -v '^src-tauri/src/search/'`
**Status:** introducing
**Decision:** see ADR-0001
