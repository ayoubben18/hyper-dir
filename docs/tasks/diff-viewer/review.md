# Post-Implementation Review: Diff viewer
**Reviewed**: 2026-12-14   **Scope**: missions 1–2 + protect / commit b77d4b0..1ab0a74

## Applied — safe fixes ✅ (commit "refactor(diff-viewer): post-review cleanup")
- [slop-defender] dropped the unused `Default` derive and `#[default]` on `DiffStyle`; `Settings::default()` is the one place the default lives — src-tauri/src/settings/mod.rs
- [slop-defender] inlined the pass-through `letterOf` into `DiffBar` — src/reader/diff/index.tsx
- [reusability-inspector] `git/diff.rs` maps a raw status code to a Letter through `status::letter` instead of a second copy of the table — src-tauri/src/git/diff.rs, src-tauri/src/git/status.rs

## Open — need your judgment ⬜
### [cleaner-architecture] `window_view_split_view` makes every caller resend the Split's other fields
- **Files**: src-tauri/src/window_view/mod.rs (`window_view_split_view`), src-tauri/src/window_view/view.rs (`WindowView::set_view`); callers src/reader/split.tsx (ViewSwitch), src/reader/diff/index.tsx ("Show file", All / Staged / Not staged), src/reader/diff/text-diff.tsx (StyleSwitch)
- **Why it matters**: each caller changes one of `view` / `against` / `style` but sends all three from its props. A click from a render taken before `WindowViewChanged` arrives resends an old `style` and restores an override a `diffStyle` change just cleared. "Switching to the Diff resets `against` to all" is applied both in `WindowView::open` and in ViewSwitch.
- **Suggested change**: make the three arguments optional ("an absent argument keeps its value", as `window_view_git` does), move the `against` reset into `set_view`, and have each caller send only its own field; add a `view.rs` case where an absent `style` stays. Interface change: bindings, `docs/seams/window-view.md`, four call sites.

## Clean lenses
- Checked: cleaner-architecture read the diff across content.rs, file_diff, git, settings, window_view, worktree_files and every touched UI file; slop-defender the same plus diff.css and the tests; reusability-inspector searched git/, reader/, git UI, settings panel and search panel for existing copies.

## Checked, dropped
- [cleaner-architecture] conflicted → `Against::All` in both `Repository::diff` and `file_diff::read`: two documented, tested lines; returning the effective `against` would be an interface change for little gain
- [cleaner-architecture] `content.rs`, `file_diff`, `rows.ts`, `Seg`, `useFindInLines`: deep enough, two or more real callers
- [cleaner-architecture] `useUnfolded` kept per Split and `useNarrow` (ResizeObserver) over a container query: recorded Shortcuts
- [slop-defender] `withBar`, `useFindInLines`'s `from = 0`, `Raw::renamed()`, the `diff_style` mutex, `registry_of` visibility, `FileDiffArgs`: each has a real job or follows an existing pattern
- [reusability-inspector] `Seg` vs settings `Segmented`: differ on purpose (fieldset, legend, note, size)
- [reusability-inspector] `ChangeRow` / Changes overview build the open target inline instead of `openFromList`: two short literals
- [reusability-inspector] `useNarrow`, `useChangeKeys`, `verified`, `head_or_empty_tree`: no existing helper to reuse

## Architecture sync
Applied in place: **Diff style** term and its place in **Settings** — CONTEXT.md (commit "docs(diff-viewer): sync architecture docs"). Seam docs, tech-stack Entry Points and dependencies were already in sync; every seam Check the diff touches is empty (theme-tokens' Check matches `src/search/search.css:243`, already on main, outside this diff).

### ⬜ "Changes" also labels a Split's Diff view on screen → `/domain-model`
- **Where**: `src/reader/split.tsx` header switch `File | Changes +a −d`; in CONTEXT.md **Changes** is a Worktree's uncommitted differences.
- **Proposed**: a Flagged ambiguities line in CONTEXT.md — the label stays, the language calls the view the **Diff**. The task decided "a label only"; recording it in the glossary is a domain call.

## PR review
PR #10 — seams: clean · rules: 1 finding, applied · security: clean (every changed file in the ledger).

### Applied ✅ (commit "refactor(diff-viewer): PR review fixes")
- [rules] the Diff style options and the 620 px side-by-side minimum were copied into the Settings panel; both now live in `src/reader/diff/style.ts`, used by the Diff bar, the narrow check and the Settings row

### Open ⬜
- none new; the open post-implementation finding (`window_view_split_view` resends every field) stands
- [seams, outside this diff] the theme-tokens Check matches `src/search/search.css:243` (`font-size: 0.9em`) while the seam says `settled` — from cross-project-search, on main
