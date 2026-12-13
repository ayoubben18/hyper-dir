# Search

**Interface:**
- The search state (query, names-only, regex, match case, whole word, **Search scope**, collapsed groups) lives in the **Window view**, written by `window_view_set_search`. `search` reacts to `WindowViewChanged`, `WorktreeChanged` and `RegistryChanged`; it has no write command.
- Results: Window resource `searchResults` (`search_results` + `SearchPatch`, `emit_to` the Window, read with `fold`). A patch is `{ revision, run, seq, reset, ops }`, ops `upsert(entry)` · `remove(key)` · `status`.
- `Entry` is `content { key, project, path, worktrees, hits }` or `name { key, project, path, worktrees, positions }`. `Status` is `idle` · `running` · `done { capped }` · `invalidQuery { message }`.
- `search_in_lines(lines, query)` → `{ line, start, end }` matches over the lines a view shows (file lines, rendered Markdown blocks, Diff rows); every Find uses it.
- Engine: `engine::scan(source: &impl Source, plan, cancel, emit)`, pure; `Source` lists and opens files.

Invariants:
- A new search state cancels the running scan before the next one starts; within a run, patches arrive in `seq` order, `reset` first.
- The scope is the Window's `shown` set; a hidden or removed scope falls back to all.
- Files come from `Repository::files` through `worktree_files::listed`, read only through `worktree_files::open` with `search_reader`. Binary files drop their hits; caps 1000 hits per file, 20000 total, 500 names.
- One entry per Project and path; content entries group Worktrees whose bytes are identical (xxh3-128).
- `WorktreeChanged` re-scans only its paths and patches the entries in place.
- A bad pattern is a `status`, never an error. Results are never stored.

**Files:**
- `src-tauri/src/search/` — runs per Window, engine, matchers (grep crates, `nucleo-matcher`), commands and events
**Adapters:** `WorktreeFiles` source in the app; `MemSource` in tests.
**Callers never:** match file contents or names outside `search/`; call `grep_*::Searcher::search_path` or `search_file`; import `grep_*` or `nucleo_matcher` outside `src-tauri/src/search/`.
**Check:** `grep -rnE 'grep_(searcher|regex|matcher)|nucleo_matcher|search_path\(|search_file\(' src-tauri/src | grep -v '^src-tauri/src/search/'`
**Exceptions:** `src/reader/find/match.ts` (`findInLines`) is Find's UI-side matcher until `search_in_lines` replaces it.
**Status:** introducing
**Decision:** see ADR-0001
