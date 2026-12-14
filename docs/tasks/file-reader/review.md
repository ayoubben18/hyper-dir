# Post-Implementation Review: File reader
**Reviewed**: 2026-12-13   **Scope**: missions 1–5 + protect / commits 779964e..079736f

## Applied — safe fixes ✅ (commit 2569b45)
- [reusability-inspector] one `CoreError::at_folder(error, folder)` for "not found → `folderMissing`", used by `git::canonical_folder`, `worktree_files::confine` and `folder::list` (was three inline copies) — src-tauri/src/error.rs, git/mod.rs, worktree_files/{confine,folder}.rs
- [reusability-inspector] one `Reveal` type, in `src/files/files-panel.tsx`; `projects-panel.tsx` imports it

## Open — need your judgment ⬜
### ✅ [cleaner-architecture] Find on rendered Markdown is three exports the caller wires up
- **Files**: src/reader/find/rendered.ts (`useFoundRendered`, `paintFound`), find/find-bar.tsx (`useCurrentMatch`), src/reader/markdown/index.tsx:87-90
- **Why it matters**: the ordering, effect dependencies and cleanup of painting are Find internals living in the Markdown module; `paintFound` and `useFoundRendered` have one caller and are always used together.
- **Suggested change**: one hook `useRenderedFind(root, query, reveal) -> { count, index, step }` in rendered.ts; export it instead.
- **Resolved** in ed5f2f8: `useFindRendered(find, setFind, root, reveal)` returns the find bar, like `useFindInLines`; tested through `MarkdownView`.

### ✅ [slop-defender, reusability-inspector] `ProjectsPanel`'s `reveal` prop is dead
- **Files**: src/shell/panels.tsx:23 (`reveal={null}`), src/shell/projects-panel.tsx (`reveal` prop, `ProjectCard` scroll effect), projects-panel.test.tsx:42
- **Why it matters**: the only caller passes a constant `null`, so the scroll-into-view effect never runs; readers see a feature that does not exist.
- **Suggested change**: delete the prop, effect and test argument, or give the panel the in-panel caller the constraint describes. Left open because the task constraint keeps the Projects panel's reveal.
- **Resolved** in 3a9b763: its caller is now real: adding a Project calls `revealProject(path)`, which scrolls to the new card (tested).

## Clean lenses
- slop-defender: no further findings. Checked: all Rust and UI files in the diff, comments sampled, every added test mapped to `## Protected`.

## Checked, dropped
- [cleaner-architecture] `off_main`, `revision::next`, `Confined`, `useResources`, `VirtualRows`, `useHighlighting` / `useTopLine` — each has several callers or is a deep seam
- [cleaner-architecture] react-markdown in the main bundle — named shortcut (Mission 4), performance not depth
- [slop-defender] `sizeText(... ?? 0)` — bindings type `size` as `number | null` (specta f64)
- [slop-defender] bounds checks in `WindowView::{close_split, focus, scrolled, set_mode}` — indices cross IPC, a trust boundary
- [reusability-inspector] http/https/mailto allowlist in both `external.rs` and `links.ts` — the Rust copy is the trust check
- [reusability-inspector] `watch::open_error` left out of `at_folder` — its message differs

## Architecture sync
Applied in place (commit 44f79e6): tech-stack opener use, Highlighter → settled, Worktree files → settled (`listed`, `open` still introducing).

### ✅ Window view seam doc omits the per-Window view this task built
- **Doc**: docs/seams/window-view.md `**Interface:**` (at its 400-word budget)
- **Missing**: the view holds expanded Projects and folders, Tabs, Splits and the focused Split; `window_view_get` reads the calling Window's view, each `window_view_*` change saves it and emits `WindowViewChanged` to that Window only; ignored folders expanded and files opened become its Followed paths (`WorktreeWatchState::follow`). Files line could name `view.rs`.
- **Why open**: fitting it needs a cut elsewhere in the doc → `/update-architecture`.
- **Resolved** in 5875a0f (window-views sync): the seam's Interface states one view per Window, `window_view_get`, `WindowViewChanged` to that Window only and Followed paths.

## PR review
PR #6. Applied (refactor(file-reader): PR review fixes): `file_read` returns `binary` for a non-regular file instead of blocking on a FIFO [security]; one `touches(path)` stale check for `file` and `filesExist` [rules]; `showHere` / `tabKey` in `labels.ts` replace three inline copies each [rules]; `search.md` records Find's UI-side matcher under **Exceptions** [seams].

### ✅ [rules] Two modules each ask git which paths it ignores
- **Files**: src-tauri/src/worktree_files/folder.rs (`mark_ignored`), src-tauri/src/window_view/mod.rs (`follow`)
- **Why it matters**: both know to discover the repository from the Project and query a Worktree; a change to how ignore marks resolve needs two edits.
- **Suggested change**: one Worktree files function "ignored paths of a Worktree" that both call (changes that seam's interface).
- **Resolved** in 7ea2543: `worktree_files::ignored(project, worktree, paths)`, called by `folder::list` and `window_view::follow`; seam doc updated.

Seams: clean after the fix. Security: clean after the fix (confinement, `external_open` scheme check, sanitizer, CSP and capabilities verified).

## Resolved after review ✅ (refactor/window-view-core)
- [cleaner-architecture] Followed paths: `WindowViews::change` returns every Worktree whose read paths changed and `window_view::change` hands those over again (released ones as empty); the per-command `follow` calls are gone; a replaced Preview tab now releases its path (tested) — 0c4074e
- [rules] three-Split limit: the core exports `MOST_SPLITS` through the bindings; `split.tsx` and the Changes overview read it from `src/core` — 368b4fe
- PR review (#19): clean — seams 0 · rules 0 · security 0
