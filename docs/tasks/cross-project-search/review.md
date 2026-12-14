# Post-Implementation Review: Cross-project search
**Reviewed**: 2026-12-14   **Scope**: missions 1–3 + protect / commits 84608bb..6a5fcbd

## Applied — safe fixes ✅ (commit 2084494)
- [reusability-inspector] the Search panel's three hand-written `--pc` styles now call `identityStyle(project)` (parameter widened to `{ colour }`) — src/search/search-panel.tsx, src/reader/labels.ts
- [reusability-inspector] `asked.ts` `keyOf` replaced by the existing `tabKey` — src/reader/find/asked.ts

## Open — need your judgment ⬜
### [cleaner-architecture] the patch protocol (run, `seq`, reset) lives outside `Held` and is untested
- **Files**: src-tauri/src/search/runs.rs (`restart`, `patch`, `send`), src-tauri/src/search/held.rs (public `run`, `seq`, `entries`, `status`), src-tauri/src/search/live.rs (two "same run?" checks)
- **Why it matters**: the seam promises "patches arrive in `seq` order, `reset` first", but callers bump `run`/`seq` and compare run numbers by hand in three places, all in Tauri-bound code the protect step could not reach; a slip there sends out-of-order or stale patches with no test failing.
- **Suggested change**: `Held::restart(status) -> (run, SearchPatch)`, `Held::commit(ops) -> Option<SearchPatch>`, `Held::is_run(n)`; fields private; test the ordering invariant on `Held` directly.

## Clean lenses
- slop-defender: no findings. Checked: `search/*.rs`, the menu, git, worktree_files and window_view diffs, `src/core/search.ts`, `src/search/*`, `src/reader/find/*`, shell.

## Checked, dropped
- [cleaner-architecture] `Source` trait with one adapter — it has two (`WorktreeFiles`, `MemSource`)
- [cleaner-architecture] two hit-cap implementations (`engine::within_cap`, `Held::within_caps`) — atomics across scan threads vs sequential held entries
- [cleaner-architecture] `asked.ts` module-level ask channel — small, one webview, no better home in the open target
- [cleaner-architecture] `useSearchOpen` mirroring the shell's `mode` into `search.open` — `mode` was local state before this task; moving it is its own reshape
- [slop-defender] `Opened`'s three failure variants treated alike by search — the Worktree files seam documents them
- [slop-defender] `window_view_set_search` validating the scope although `resolve` falls back — IPC trust boundary, like hide/show
- [reusability-inspector] `search::Query` vs the Window view's search fields — embedding would change `window-views.json` and make `window_view` depend on `search`
- [reusability-inspector] `worktree_files::open` vs `content()` / `line_count` — open without reading vs read whole file
- [reusability-inspector] `live.rs` coalescing vs `git_status`'s scheduler — per-Window pending changes vs per-Worktree recompute

## Architecture sync
Applied (commit 2d6b1da): search seam and Worktree files `listed`/`open` → settled (both Checks print nothing); tech-stack Events heading names the per-Window events; CONTEXT.md gains **Search panel**.

Open ⬜
- **Core bridge: request-and-answer hook not in the interface** — `useFoundInLines(lines, query)` (`src/core/search.ts`) calls a command per args and drops stale replies; `docs/seams/core-bridge.md` lists only resources, `useCommand` and `useCoreEvent`. The doc is at 399/400 words, so documenting it needs a cut → `/update-architecture`.
- **Find and Go to file as domain terms?** — whether **Find** (matching inside one Split) and **Go to file** (⌘P, names only) become CONTEXT.md terms → `/domain-model`.

## PR review
PR #9. Seams: clean (all six Checks print nothing). Security: clean (every changed file in the ledger). Rules: 3 findings, all applied as safe fixes:
- ✅ `SearchScope::includes(&ShownProject)` replaces the scope match copied in `WindowView::resolve` and `search::runs::plan`
- ✅ `engine::Copy` renamed `WorktreeCopy` (it hid the prelude's `Copy`)
- ✅ the cap note reads "Showing the first results. Narrow the search." (it said 20,000 also when the 500-name cap hit)

Open ⬜
- **[rules] `Status::Done { capped }` doesn't say which cap was hit** — `src-tauri/src/search/` `Status`, `src/search/search-panel.tsx` `Summary`. The UI can't name the limit (20 000 hits vs 500 names), so the note stays generic instead of the planned "Showing first 20,000". Fix: `Done { capped: Option<Cap> }` naming the limit, or accept the generic text.
