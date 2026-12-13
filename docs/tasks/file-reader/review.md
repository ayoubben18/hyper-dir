# Post-Implementation Review: File reader
**Reviewed**: 2026-12-13   **Scope**: missions 1–5 + protect / commits 779964e..079736f

## Applied — safe fixes ✅ (commit 2569b45)
- [reusability-inspector] one `CoreError::at_folder(error, folder)` for "not found → `folderMissing`", used by `git::canonical_folder`, `worktree_files::confine` and `folder::list` (was three inline copies) — src-tauri/src/error.rs, git/mod.rs, worktree_files/{confine,folder}.rs
- [reusability-inspector] one `Reveal` type, in `src/files/files-panel.tsx`; `projects-panel.tsx` imports it

## Open — need your judgment ⬜
### [cleaner-architecture] Followed paths updated per command; a replaced Preview tab's path is never released
- **Files**: src-tauri/src/window_view/mod.rs (`window_view_open`, `_close_tab`, `_expand`, `follow`), window_view/view.rs (`WindowView::open`)
- **Why it matters**: open an ignored file in Worktree A as the Preview tab, then single-click a file in Worktree B: the A file stays a Followed path for the Window's life, producing watcher events and re-reads for a file nothing shows. Each command must know which Worktrees a rule touched.
- **Suggested change**: make `change` the one place that pushes follow sets: diff `read_paths` per (Project, Worktree) before and after the closure and call `follow` for each changed set (empty when none left); drop the per-command calls.

### [cleaner-architecture] Find on rendered Markdown is three exports the caller wires up
- **Files**: src/reader/find/rendered.ts (`useFoundRendered`, `paintFound`), find/find-bar.tsx (`useCurrentMatch`), src/reader/markdown/index.tsx:87-90
- **Why it matters**: the ordering, effect dependencies and cleanup of painting are Find internals living in the Markdown module; `paintFound` and `useFoundRendered` have one caller and are always used together.
- **Suggested change**: one hook `useRenderedFind(root, query, reveal) -> { count, index, step }` in rendered.ts; export it instead.

### [slop-defender, reusability-inspector] `ProjectsPanel`'s `reveal` prop is dead
- **Files**: src/shell/panels.tsx:23 (`reveal={null}`), src/shell/projects-panel.tsx (`reveal` prop, `ProjectCard` scroll effect), projects-panel.test.tsx:42
- **Why it matters**: the only caller passes a constant `null`, so the scroll-into-view effect never runs; readers see a feature that does not exist.
- **Suggested change**: delete the prop, effect and test argument, or give the panel the in-panel caller the constraint describes. Left open because the task constraint keeps the Projects panel's reveal.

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

### ⬜ Window view seam doc omits the per-Window view this task built
- **Doc**: docs/seams/window-view.md `**Interface:**` (at its 400-word budget)
- **Missing**: the view holds expanded Projects and folders, Tabs, Splits and the focused Split; `window_view_get` reads the calling Window's view, each `window_view_*` change saves it and emits `WindowViewChanged` to that Window only; ignored folders expanded and files opened become its Followed paths (`WorktreeWatchState::follow`). Files line could name `view.rs`.
- **Why open**: fitting it needs a cut elsewhere in the doc → `/update-architecture`.

## PR review
PR #6. Applied (refactor(file-reader): PR review fixes): `file_read` returns `binary` for a non-regular file instead of blocking on a FIFO [security]; one `touches(path)` stale check for `file` and `filesExist` [rules]; `showHere` / `tabKey` in `labels.ts` replace three inline copies each [rules]; `search.md` records Find's UI-side matcher under **Exceptions** [seams].

### ⬜ [rules] The three-Split limit lives in two places
- **Files**: src/reader/split.tsx:9 (`MOST_SPLITS = 3`, "Up to 3 splits"), src-tauri/src/window_view/view.rs:116 (`SPLITS = 3`)
- **Why it matters**: change one and the Split button enables against a limit the core no longer applies.
- **Suggested change**: let the core own it (e.g. a `canSplit` field on the view) and drop the UI copy.

### ⬜ [rules] Two modules each ask git which paths it ignores
- **Files**: src-tauri/src/worktree_files/folder.rs (`mark_ignored`), src-tauri/src/window_view/mod.rs (`follow`)
- **Why it matters**: both know to discover the repository from the Project and query a Worktree; a change to how ignore marks resolve needs two edits.
- **Suggested change**: one Worktree files function "ignored paths of a Worktree" that both call (changes that seam's interface).

Seams: clean after the fix. Security: clean after the fix (confinement, `external_open` scheme check, sanitizer, CSP and capabilities verified).
