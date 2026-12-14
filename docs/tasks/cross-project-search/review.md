# Post-Implementation Review: Cross-project search
**Reviewed**: 2026-12-14   **Scope**: missions 1–3 + protect / commits 84608bb..6a5fcbd

## Applied — safe fixes ✅ (commit 2084494)
- [reusability-inspector] the Search panel's three hand-written `--pc` styles now call `identityStyle(project)` (parameter widened to `{ colour }`) — src/search/search-panel.tsx, src/reader/labels.ts
- [reusability-inspector] `asked.ts` `keyOf` replaced by the existing `tabKey` — src/reader/find/asked.ts

## Resolved after review ✅
- [cleaner-architecture] the patch protocol (run, `seq`, reset) lived outside `Held` and was untested → `Held::restart` / `commit` / `is_run` / `results`, fields private, ordering tested on `Held` (commit a2a502a)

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

Resolved ✅ (commit d57882d)
- **Core bridge: request-and-answer hook** — `docs/seams/core-bridge.md` names it, `useFoundInLines` as the exemplar (cut elsewhere to fit).
- **Find and Go to file as domain terms** — decided: **Find** is a CONTEXT.md term; Go to file is not, ⌘P opens the **Spotlight** names-only ("quick open" is already an _Avoid_).

## PR review
PR #9. Seams: clean (all six Checks print nothing). Security: clean (every changed file in the ledger). Rules: 3 findings, all applied as safe fixes:
- ✅ `SearchScope::includes(&ShownProject)` replaces the scope match copied in `WindowView::resolve` and `search::runs::plan`
- ✅ `engine::Copy` renamed `WorktreeCopy` (it hid the prelude's `Copy`)
- ✅ the cap note reads "Showing the first results. Narrow the search." (it said 20,000 also when the 500-name cap hit)

Resolved ✅
- **[rules] `Status::Done { capped }` didn't say which cap was hit** → `capped: Vec<Cap>` (`names`/`hits { limit }`); the Spotlight foot says "Showing the first 20,000 matches" / "the best 500 names" (commit a2a502a)

PR #17 (Held patch protocol, named caps). Seams: clean (both Checks print nothing). Security: clean (all 15 files in the ledger). Rules: 1 finding, applied:
- ✅ `runs::send(Option<SearchPatch>)` kept send-under-lock only by comment → `runs::commit(app, label, &mut Held, ops)` takes the locked `Held`, so the order is enforced by the signature
