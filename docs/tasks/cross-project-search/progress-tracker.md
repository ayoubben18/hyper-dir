# Task: Cross-project search

**Status**: In dev
**Type**: Full-stack
**Created**: 2026-12-13
**Roadmap**: mac-daily-driver (depends on window-views; builds on worktree-watching, file-reader)

## Problem
The Search panel is a placeholder. The user can't find a file or a line across their Projects and Worktrees without leaving the app.

## Outcome
⌘⇧F searches file names and contents across the Window's visible Projects, live, as the user types. ⌘⌥F narrows to the current Project, chips narrow to one Worktree. Identical files across Worktrees show once. Results stay current while files change, and a click opens the file at its line with the matches marked.

## Constraints / Notes
- Files searched: git's list per Worktree (`git ls-files --cached --others --exclude-standard`): tracked files plus untracked files that aren't ignored. Ignored paths, Followed paths among them, are never searched.
- Contents: literal, smart case, with Regex, Match case and Whole word toggles (kept per Window). Names: fuzzy over relative paths (letters in order, ranked, file-name bonus); the toggles look disabled in Names only.
- Grouping per Project: a name result groups Worktrees with the same relative path ("also in"); a content result groups Worktrees with the same path and byte-identical content ("identical in"). A differing copy is its own entry. First chip: the focused file's Worktree, else the Main worktree.
- Typing: debounce 150 ms in the UI; a new query cancels the running scan at once; results stream in ~50 ms batches with "Searching… n files". Caps: 1000 hits per file, 20000 total, 500 names; past a cap "Showing first 20,000. Narrow the search." Binary files (NUL byte anywhere the scan reads) and files over 10 MB are skipped; snippets are trimmed around the match. Empty query: no scan, the prototype's hint.
- Live: while a query is set, a `WorktreeChanged` re-scans only its paths and patches their entries; a Worktree's file list is fetched again when its paths change; a rescan batch re-runs that Worktree.
- State in the Window view: query, names-only, toggles, Search scope, collapsed groups. Restored on relaunch and re-run when the Search panel was open; results never stored.
- Opening: click a hit → Preview tab at the line in the focused Split; double-click keeps; ⌘-click opens beside; a name result opens at the top, a content file row at its first hit; Worktree chips open that copy at the same line; Enter opens the first (or selected) result, ↓/↑ move. The opened Split's Find bar is filled with the query and toggles, "n of m" starting at the clicked line; Find in file gains the Regex, Match case and Whole word toggles.
- Scope: ⌘⇧F = all visible Projects; ⌘⌥F toggles the current Project (the focused Split's file's Project, else the last clicked in rail or tree, else stays all); Worktree chips when the scoped Project has more than one shown Worktree; ⌘P = Names only. Chips show counts; footer "2 hidden, 1 missing project not searched" (Hidden projects and Missing projects counted apart). A scope that gets hidden or removed falls back to all.
- Order: Project groups in rail order; names by score; contents by path, hits by line. Errors: an unreadable file is skipped; a Worktree whose listing fails shows one line in its group; a bad pattern shows "Invalid pattern" under the field.
- Menu: Edit › Find gets Search All Projects ⌘⇧F, Search This Project ⌘⌥F, Go to File ⌘P, sent to the focused Window.
- Out of scope: replace, search history, include/exclude globs, searching ignored or Followed paths.
- grep-searcher's binary detection over a slice misses late NULs: always `search_reader`, and drop a file's hits when `binary_byte_offset()` is set. Hashing reads the rest of a file past the per-file cap.
- Outside the blast radius: none.

## Architecture
Fit, with one new seam and two seam extensions. Feature modules own their state, react to each other through events, and reach disk through Worktree files; search slots in as one more feature module. Missing pieces: a Core bridge resource that merges patches into what the UI holds (today `apply` replaces it), and a way to list and stream Worktree files without leaving the Worktree files seam.

```
UI  Search panel ──window_view_set_search──▶ window_view (search state, shown) ──WindowViewChanged──┐
       ▲ useResource(searchResults) · fold                                                         ▼
Core   search ◀──WorktreeChanged / RegistryChanged──   search (run per Window, cancel) ── engine::scan(Source)
         └─ SearchPatch {run, seq, ops} emit_to       Source = worktree_files::listed/open ─▶ Git seam files
```
Unlocks: always-on's global hotkey opens search by writing a Window view; a later result kind is one more matcher inside `search/`.

## Placement
- file list → extend the Git seam: `Repository::files(worktree)` over `git ls-files -co --exclude-standard -z` (one more read query of the documented shape)
- confined listing and streaming → extend Worktree files: `listed(app, worktree)`, `open(&Confined) -> Opened` (seam doc updated 2026-12-13)
- patched Window resources → extend the Core bridge: `defineResource({ read, event, fold })` (seam doc updated 2026-12-13)
- search runs, engine, matching, grouping, caps, live patches → introduce `src-tauri/src/search/` (seam `docs/seams/search.md`, hybrid design picked 2026-12-13)
- search state → extend `window_view` (Store fields, `window_view_set_search`, `WindowViewChanged`; seam doc and the Window view term updated 2026-12-13)
- deepen: `menu.rs` needs a new event struct, bridge entry and UI listener per menu item (`SettingsRequested`, window-views' `NewWindowRequested`, three search items) → one `MenuRequested { action }` emitted to the focused Window (mission 1)
- content matching → adopt `grep-searcher@0.1.18`, `grep-regex@0.1.15`, `grep-matcher@0.1.10` inside `search/` (checked 2026-12-13)
- fuzzy names → adopt `nucleo-matcher@0.3.1` (override: Maintained, accepted 2026-12-13) inside `search/`, plus a file-name bonus
- identical check → adopt `xxhash-rust@0.8.21` (already in Cargo.lock) feature `xxh3`, `xxh3_128`
- parallel scan → build: `std::thread::scope` + shared `AtomicUsize` index, `AtomicBool` cancel
- Search panel → introduce `src/search/` (replaces the Search placeholder in `src/shell/panels.tsx`); virtual rows reuse `src/reader/virtual-rows.tsx`
- open a result → reuse file-reader's open target `{ worktree, path, line, where, keep }`
- Find in file → its matching moves into `search/` as `search_in_lines(lines, query)` (critique-plan, 2026-12-13: one matcher, none in the UI; reconcile-roadmap 2026-12-13: takes the view's lines, not a file, so Diff and rendered Markdown Find use it too); `src/reader/` Find keeps the bar and gains the toggles

## Adopt or Build
Checked 2026-12-13 (full evidence: `sub-agents-outputs/adopt-or-build.md`).

| Piece | Verdict | Library | Why |
| --- | --- | --- | --- |
| content matching | adopt | grep-searcher@0.1.18 + grep-regex@0.1.15 + grep-matcher@0.1.10 | released 2026-11-22 with ripgrep 16.0.0, ~14M recent downloads, Unlicense/MIT, MSRV 1.96, 0 advisories; spike: smart case + word, line numbers and per-line ranges |
| ↳ | lost | regex@1.13.2 alone | healthy, but line splitting, numbering, streaming and binary detection by hand |
| fuzzy names | adopt (override: Maintained, accepted 2026-12-13) | nucleo-matcher@0.3.1 | only path mode; 7.0M recent, no new crates; MPL-2.0 used unmodified; last release 2024-02-20 |
| ↳ | lost | frizbee@0.13.0 · fuzzy-matcher@0.3.7 | five breaking releases in 2026, no path mode · archived |
| parallel scan | build | none | `thread::scope` ~10 lines; threads end with the search |
| ↳ | lost | rayon@1.12.0 | 15 parked threads for the app's life after one `par_iter` |
| identical check | adopt | xxhash-rust@0.8.21 (`xxh3`) | in Cargo.lock, BSL-1.0, 0 advisories; 128-bit |
| ↳ | lost | blake3@1.8.9 · std DefaultHasher | C build step, crypto not needed · 64-bit, unstable across releases |

## UI Spec
Reference: `docs/prototypes/rail-git.html` (user-supplied; prototype-ui skipped) — `searchShell`, `renderSearchDyn`: field with clear (`.s-field`), "Projects to search" chips with counts (`.chips`, `.chip.zero`), Worktree chips (`.wtchips`), Names and contents / Names only switch (`.seg.full`), summary (`.s-sum`, `.scoped` with "Search all projects"), groups (`.sg`, `.sg-h` sticky, collapsible), `File names` / `Contents` subheads, rows (`.r-file`, `.r-line` with `.ln` and marked snippet), Worktree chips line (`.wtl`, "also in" / "identical in"), hidden footer (`.s-foot`). Not in the prototype: Regex / Match case / Whole word icon toggles at the right end of the field; "Searching… n files" and cap notes in `.s-sum`; "Invalid pattern" under the field; keyboard selection ring on rows.

## Missions
- [x] Mission 1: Groundwork — patched resources, one menu event, Worktree files for scanning — verify: build
  - Core bridge: `defineResource({ read, event, fold(held, payload, args) })`; revisions still drop older payloads
  - `menu.rs`: one `MenuRequested { action }` emitted to the focused Window; Settings (and window-views' New Window, if landed) moved onto it; UI listens once
  - Git seam: `Repository::files(worktree)` (`ls-files -co --exclude-standard -z`)
  - `worktree_files`: `listed(app, worktree)` (root resolved once, escaping symlinks and `.git/` dropped), `open(&Confined) -> Opened` (reader, `tooLarge` over 10 MB, `missing`)
  - `bridge.rs`, `pnpm bindings`
- [ ] Mission 2: Search across Projects, end to end — verify: build
  - install `grep-searcher = "=0.1.18"`, `grep-regex = "=0.1.15"`, `grep-matcher = "=0.1.10"`, `nucleo-matcher = "=0.3.1"`, `xxhash-rust = { version = "=0.8.21", features = ["xxh3"] }`
  - `window_view`: search state fields, `window_view_set_search(state)`
  - `src-tauri/src/search/`: `engine::scan(Source, plan, cancel, emit)` with `WorktreeFiles` and `MemSource` sources; matchers (smart case / regex / word via grep, `search_reader`, binary drop; nucleo path mode + file-name bonus); per-Project grouping with xxh3-128; caps; `thread::scope` workers; one run per Window, cancelled on a new state; 50 ms `SearchPatch` batches (`run`, `seq`, `reset`, ops); scope from `shown` with fallback; `search_results`; re-run on launch when the panel was open
  - UI `src/search/`: `searchResults` fold resource; panel per the UI Spec (field, toggles, switch, Project and Worktree chips with counts, groups, snippets, summary, caps, hidden footer, hints, Invalid pattern), virtualized
  - `search_in_lines(lines, query)` → `{ line, start, end }` matches through the same matcher; Find in file (File and Diff views) switches to it (no matching in the UI) and gains Regex, Match case, Whole word
  - opening: Preview tab at the line, double-click keeps, ⌘-click beside, Worktree chips, Enter / ↓ / ↑; Find bar filled with query and toggles
  - keys and menu: ⌘⇧F, ⌘⌥F (current Project), ⌘P names only; Edit › Find items through `MenuRequested`
  - `bridge.rs`, `pnpm bindings`; tech-stack (commands, events, packages)
- [ ] Mission 3: Live results while files change — verify: build
  - `search` reacts to `WorktreeChanged`: re-scan only its paths in the current scope, `upsert` / `remove` their entries (grouping recomputed for that path), refetch the Worktree's file list, full Worktree re-run on a rescan batch
  - `RegistryChanged` and visibility changes: drop entries of removed or hidden Projects and Worktrees; scope fallback to all

## Mission Summaries
### Mission 1: Groundwork
- **Files**: `src-tauri/src/menu.rs`, `bridge.rs`, `git/mod.rs`, `worktree_files/{confine,file}.rs`; `src/core/bindings.ts` (generated), `src/shell/shell.tsx`; `docs/architecture/tech-stack.md`, `docs/seams/{git,worktree-files}.md`
- **Built**: Core bridge `fold` already did what search needs (merges a patch into the held value, early patches fold in after the first read, `fold` judges its own revisions): unchanged. Menu: `SettingsRequested` and `NewWindowRequested` deleted; one `MenuRequested { action: MenuAction }` (`settings` · `newWindow`, serde camelCase) is emitted with `emit_to` to the focused Window; a menu item's id is its action's JSON, so `on_event` maps it back with `serde_json::from_str` (no table), and `item(app, action, text, accelerator)` builds one. Close Window unchanged. The shell listens once (`useCoreEvent("menuRequested", …)`). Git: `Repository::files(worktree)` runs `ls-files --cached --others --exclude-standard -z` through `run::git`, sorted and deduped (an unmerged path is listed once per stage; checked by hand). Worktree files: `confine::listed(app, worktree)` (via `listed_in(registry, …)`) checks the Worktree is registered and canonicalizes its root once (`rooted`, now shared with `within`), resolves each folder once (cached, `canonical` keeps a missing tail), `lstat`s each file and resolves only symlinks; drops a file outside the root, under `.git`, a broken symlink, or a second path to the same file. `file::open(&Confined) -> Opened` = `File { file, size }` · `TooLarge { size }` (over `TEXT_LIMIT`, 10 MB) · `Missing` (NotFound) · `Unreadable` (not a regular file, so a FIFO never blocks, or any other IO error).
- **Verified**: `build` — `pnpm bindings`, `pnpm typecheck`, `pnpm lint`, `pnpm build`, `pnpm test` (29 passed); `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test` (71 passed, bindings current). Two new tests: `confine::a_listing_keeps_gits_files_once_and_drops_symlinks_leaving_the_worktree`, `file::opening_gives_a_file_or_says_it_is_too_large_missing_or_not_a_file`. Git, worktree-files and core-bridge Checks print nothing; `check-docs` 0 failing. No existing test edited.
- **Not verified**: the GUI app (⌘, and ⌘N through `MenuRequested`).
- **Integrates with**: Mission 2 — add a `MenuAction` variant (`searchAll`, `searchProject`, `goToFile`) and an `item(app, MenuAction::…, "…", "CmdOrCtrl+Shift+F")?` in the Edit submenu, then a branch in `shell.tsx`'s `menuRequested` handler. `Repository::files(&self, worktree: &Path) -> CoreResult<Vec<PathBuf>>`. `worktree_files::confine::listed(app: &AppHandle, worktree: &Path) -> CoreResult<Vec<Confined>>` and `worktree_files::file::{open(file: &Confined) -> Opened, Opened}`: not re-exported from `worktree_files/mod.rs` yet and marked `#[expect(dead_code)]` / `#[cfg_attr(not(test), expect(dead_code))]` — Mission 2 adds `pub use confine::listed; pub use file::{Opened, open};` and removes the three `expect`s (they fail once used, so they cannot be forgotten).
- **Shortcuts**: Settings with no focused Window is dropped (no `reach(lastUsed)` exists to fall back on). `open` checks metadata before opening, as `read` does, so a file swapped for a FIFO in between could still block. A symlink inside the Worktree lists under its target's path (`relative` is symlinks resolved), so the alias itself is never a result.

## Protected
_Filled in by the protect step after the last mission._
