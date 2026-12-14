# Task: Diff viewer

**Status**: In dev
**Type**: Full-stack
**Created**: 2026-12-13
**Roadmap**: mac-daily-driver (depends on file-reader, git-status)

## Problem
The app lists a Worktree's Changes with letters and line counts, but the user cannot read what changed: a changed file opens only as its current text, and a deleted file cannot be opened at all.

## Outcome
From the Changes overview, the Git panel or a Split's header, the user reads a changed file's **Diff** in a Split, unified or side by side, with long unchanged runs folded, changed words marked, and the Diff following changes on disk.

## Constraints / Notes
- Which Diff (open target `against`): Git panel Staged row → staged (index vs last commit); Not staged row → not staged (working tree vs index); Changes overview, tree, Split switch → all (working tree vs last commit). The Diff bar shows All / Staged / Not staged only when the file is in both lists.
- Split view (`view: 'file' | 'diff'`; the on-screen label of `diff` is "Changes", a label only): header switch `File | Changes +a −d` when the Tab's file has Changes (from the git status resource). Changes overview and Git panel rows open the file's Diff; tree and links open the file; a deleted file opens only as its Diff (git-status's "Diff arrives with the diff viewer" rows become clickable). Opening an already-shown Tab from a Changes overview or Git panel row flips its Split to the Diff. View, `against` and style are kept per Split in the Window view.
- Diff style: Setting "Diff style" (Unified default / Side by side); each Split's Diff bar overrides it; changing the Setting clears overrides. A Split under 620 px shows unified with "This split is too narrow for side by side, so the diff is unified."
- Context: 3 lines around each change; unchanged runs over 8 lines fold into "N unchanged lines", click to unfold; unfolded runs kept while the Tab is open (not persisted).
- Word marks on paired removed/added lines (jsdiff `diffWordsWithSpace`), skipped on lines over ~500 characters or pairs where over half the words differ.
- Counts in the Diff bar are git's: hunks come from `git diff -U0`, run with the same flags as git-status's numstat (`--no-ext-diff --no-textconv --no-color`), so `+a −d` equals the Changes counts. For a file both staged and not staged, git-status takes the Changes overview row's counts from `git diff HEAD --numstat` (its tracker amended 2026-12-13), so they equal the All Diff.
- Special files: untracked / added → all lines added; deleted → all removed; renamed → old → new, crumb `old → new`; conflicted → last commit vs working tree (markers show as added), bar says "Conflict"; images → Before | After with sizes; other binary → "Binary file changed, 12 KB → 14 KB"; limits as File view (over ~1 MB uncoloured, over 10 MB a size note on either side); submodule → "Submodule moved abc1234 → def5678"; mode only → "File mode changed 644 → 755".
- Reading: ⌥↓ / ⌥↑ next / previous change (wraps, "change 2 of 7"); ⌘F searches the Diff's lines and unfolds a hit; clicking a new-side line number opens File view at that line in the same Split; Markdown diffs as source.
- Live: the Diff re-reads on `WorktreeChanged` naming its path, a git change (index/HEAD moved) or `rescan`. No Changes left → "No changes left in this file" + Show file; the switch disappears.
- Read-only: every git run keeps `GIT_OPTIONAL_LOCKS=0` (Git seam invariant); blobs over 10 MB are never read (`git cat-file -s` first).
- Outside the blast radius: none.

## Architecture
Fit. Feature modules own their state behind the Core bridge, git goes through the Git seam, file bytes and their limits through Worktree files, per-Split state lives in the Window view, and colouring through the Highlighter. A Diff is one more core read of that shape and one more view of a Split. New pieces: two Git seam queries (`blob`, `diff`), a `file_diff` core module composing them with the Worktree's file, shared content classification (extracted, so git blobs get the File view's limits), and `src/reader/diff/` in the UI.

```
UI  Split (view: diff) ──useResource(fileDiff, {worktree, path, from, against})──┐
      rows(fileDiff, folds) → VirtualRows · highlight(old) + highlight(new) · words   │
Core  file_diff ── Repository::diff (hunks, mode, submodule) · Repository::blob (HEAD / index)
          └──── worktree_files::read (working tree side) ── content::classify (shared limits)
      stale on WorktreeChanged{files ∋ path | git | rescan}
```
Unlocks: a later commit-history view diffs any two revisions through the same `blob` + `diff`; cross-project-search can open a result straight in its Diff.

## Placement
- content classification (text / image / binary / tooLarge, lossy, plain) → extract from `worktree_files` into `src-tauri/src/content.rs`, `classify(name, bytes) -> FileContent`; `worktree_files::read` calls it (mission 1)
- changed line ranges, mode change, submodule move, binary flag → extend the Git seam: `Repository::diff(worktree, path, from, against) -> Diff` over `git diff -U0` (parser `git/diff.rs`)
- last-commit and index versions → extend the Git seam: `Repository::blob(worktree, Rev::Head | Rev::Index, path) -> Option<Blob>` (`git cat-file`, size checked first)
- composing both sides, untracked as all-added, counts, `file_diff_get` → introduce feature module `src-tauri/src/file_diff/` behind the Core bridge (one more `stale` resource; extend), off the main thread through `blocking.rs`
- Split view, `against`, style override, open target `view` / `against` → extend `window_view` (file-reader) and its open target
- Diff style default → extend Settings (`diffStyle`) and the Settings panel
- rows (unified / side by side, folds, change index) → introduce `src/reader/diff/`; renders through reuse of `virtual-rows.tsx`, the Highlighter (two callers per Diff: old and new text) and the code line markup of `src/reader/`
- word marks → adopt `diff@9.0.0`, imported only in `src/reader/diff/words.ts`
- find in a Diff → extend file-reader's find to take a line source and a `reveal(index)` (File and Diff views both supply one); matching stays in the core's `search_in_lines` (search seam), never in the UI
- entry points → extend `src/git/` rows (Changes overview, Git panel lists open with `view: diff` and their `against`; deleted rows clickable) and the Split header in `src/reader/`

## Adopt or Build
Checked 2026-12-13.

| Piece | Verdict | Library | Why |
| --- | --- | --- | --- |
| line diff | build on the Git seam (ADR-0001) | none | `git diff -U0` gives git's own ranges, so counts match git-status's numstat; one more parser beside `git/status.rs` |
| ↳ | lost | diff@9.0.0 (`structuredPatch`) | healthy, but its line matching can differ from git's, so the Diff bar and Changes counts could disagree |
| rendering (unified, side by side, folds, virtualized) | build | none | rows from hunks + two texts over the adopted `@tanstack/react-virtual` wrapper and the Highlighter; keeps one Shiki and one look with File view |
| ↳ | lost (user's choice) | @pierre/diffs@1.7.3 | healthy (released 2026-12-08, 7.4M/wk, 30 contributors, Apache-2.0, React 19 ✓, 0 advisories) but runs its own Shiki, renders in shadow DOM (our CSS and Find can't reach in), computes its own line diff, worker pool experimental |
| ↳ | lost | @git-diff-view/react@0.1.8 · react-diff-view@3.3.3 · react-diff-viewer-continued@4.4.0 · diff2html@3.8.16 | pre-1.0, 4 contributors · last release 2026-03-30 · CSS-in-JS, no virtualization · HTML strings with highlight.js |
| word marks | adopt | diff@9.0.0 | `diffWordsWithSpace`; 217M/wk, human commits 2026-11-30 (release 2026-04-13, mature), ESM + types, BSD-3-Clause, 0 advisories |
| ↳ | lost | fast-diff@1.3.0 · diff-match-patch-es@2.0.1 | unreleased since 2023-06 · character-level only, 438k/wk |

## UI Spec
Design supplied: `docs/prototypes/rail-git.html` (prototype step skipped). Copy markup and styles, not code: Split header switch (`paneHead`, `.seg sm` File / Changes `+a −d`), Diff bar (`.diff-sum`, `.what`, Unified / Side by side seg), unified rows (`uniHTML`, `.code.diff .l.add/.del`, two `.n` columns, `.m` marker), side by side (`sbsHTML`, `.sbs`, `.sc.add/.del/.emp`), narrow fallback (`.sbs-note`, container query 619 px), Settings row "Diff style". Not in the prototype: fold bar as a full-width `.hint`-styled row "N unchanged lines"; word marks as a stronger `--add-bg` / `--del-bg` mix (new tokens `--add-bg`, `--del-bg`, derived from `--ok` / `--danger`, plus `--add-word-bg`, `--del-word-bg` in `tokens.css`); "change 2 of 7" and All / Staged / Not staged seg in the Diff bar; Before | After images in two columns with sizes under each; notes (binary, too large, submodule, mode, no changes left) as `.hint` blocks.

## Missions
- [x] Mission 1: Content classification shared — extract `content.rs` from Worktree files — verify: build
  - `src-tauri/src/content.rs`: `classify(name, bytes) -> FileContent` with the limits (10 MB text, ~1 MB plain, 20 MB images, NUL in first 8 KB, lossy UTF-8, image MIME)
  - `worktree_files::read` reads bytes and calls `classify`; worktree-files seam doc points its limits at `content.rs`
- [x] Mission 2: Read a changed file's Diff in a Split, end to end — verify: build
  - Git seam: `Repository::blob(worktree, rev, path)`, `Repository::diff(worktree, path, from, against)` → `Diff { hunks, binary, mode, submodule }`; `git.md` Interface
  - `src-tauri/src/file_diff/`: `file_diff_get(worktree, path, from, against)` → `FileDiff { old, new, hunks, added, removed, kind }` (sides via `content::classify`, working tree via `worktree_files`, untracked = all added); `bridge.rs`, `pnpm bindings`
  - `window_view`: Split `view`, `against`, `style`; open target `view` / `against`; `window_view_split_view`; Settings `diffStyle` + Settings panel row (clears overrides)
  - install `diff@9.0.0`; UI `fileDiff` stale resource; `src/reader/diff/`: rows (unified, side by side, folds, pairing), word marks, Diff bar (status, `against` seg, counts, change n of m, style seg), 620 px fallback, images Before | After, notes, no-changes-left
  - ⌥↓ / ⌥↑; find takes a line source (File and Diff) and matches it with `search_in_lines` if cross-project-search has landed, else file-reader's UI matcher that it later moves; new-side line number → File at that line
  - entry points: Split header switch; Changes overview and Git panel rows open the Diff (`view: diff`) with their `against`; deleted rows clickable
  - docs: tech-stack (command, Settings field, `diff` dependency); `--add-bg` / `--del-bg` (from `--ok` / `--danger`) and `--add-word-bg` / `--del-word-bg` in `tokens.css`

## Mission Summaries
### Mission 1: Content classification shared
- **Files**: `src-tauri/src/content.rs` (new), `src-tauri/src/worktree_files/file.rs`, `src-tauri/src/lib.rs`, `docs/seams/worktree-files.md`
- **Built**: `content.rs` owns `FileContent` and the limits (10 MB text, ~1 MB plain, 20 MB images, NUL in first 8 KB, lossy UTF-8, image MIME by extension); `worktree_files::read` checks `content::limit` on the file's size, then reads and calls `content::classify`. `line_count` and `open` use `content::{PLAIN_LIMIT, TEXT_LIMIT, binary}`. Bindings unchanged.
- **Verified**: `build` — `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test` (83 passed), `pnpm bindings` (no diff), `pnpm typecheck`, `pnpm lint`, `check-docs.js`
- **Tests changed**: `a_file_reads_as_text_lossy_text_plain_text_binary_or_an_image_by_its_bytes` moved to `content.rs`; its `read_back` helper now calls `classify` instead of writing to disk, assertions unchanged
- **Integrates with**: `content::limit(name: &Path) -> u64` (check `git cat-file -s` against it before reading a blob; over it build `FileContent::TooLarge { size }`), `content::classify(name: &Path, bytes: Vec<u8>) -> FileContent` (also returns `tooLarge` for bytes over the limit), `content::FileContent`, `content::{TEXT_LIMIT, PLAIN_LIMIT}`, `content::binary(&[u8]) -> bool`
- **Gotchas**: `FileContent::Missing`'s doc says "gone from disk"; a Diff side that does not exist may want its own wording or variant

### Mission 2: Read a changed file's Diff in a Split, end to end
- **Files**:
  - core: `src-tauri/src/git/diff.rs` (new), `git/mod.rs`, `src-tauri/src/file_diff/mod.rs` (new), `content.rs`, `worktree_files/{mod,file,confine}.rs`, `settings/mod.rs`, `window_view/{view,mod,lifecycle}.rs`, `bridge.rs`, `lib.rs`
  - core bridge: `src/core/{bindings,file-diff (new),worktree-files,settings,window-view,index}.ts`
  - UI: `src/reader/diff/{index.tsx,text-diff.tsx,rows.ts,words.ts,unfolded.ts,diff.css}` (new), `src/reader/find/lines.tsx` (new), `src/reader/seg.tsx` (new), `reader/{split,code-view,file-view}.tsx`, `reader/find/index.ts`, `src/git/{change-row,changes-overview,git-panel}.tsx`, `git/changes.ts`, `git/git.css`, `src/shell/settings-panel.tsx`, `src/theme/tokens.css`
  - deps: `package.json`, `pnpm-lock.yaml` (`diff@9.0.0`)
  - docs: `docs/seams/git.md`, `docs/seams/window-view.md`, `docs/architecture/tech-stack.md`
  - tests: Split / Settings literals in 9 test files (new fields), `src/git/changes-overview.test.tsx`
- **Built**: Git seam `Repository::blob(worktree, Rev::Head | Rev::Index, path)` (`cat-file -s` first) and `Repository::diff(worktree, path, from, against)` over `git diff --raw -p -z -U0` with the shared `DIFF_SAFETY` flags. `file_diff_get` → `FileDiff { revision, kind, old, new, hunks, added, removed, mode }`; sides are `FileContent | null` classified by `content::classify` (binary is a side's content, not a kind); `fileDiff` stale resource (path, `from`, git, rescan). Split `view` / `against` / `style`, open target `view` / `against`, `window_view_split_view`, Setting `diffStyle` (a change clears every Split's `style`). UI: `src/reader/diff/` reads the Diff in a Split: pure `rows.ts` (`diffLines` weaves hunks into both texts and pairs a hunk's n-th removed line with its n-th added line; `foldsOf` folds unchanged runs over 8 lines past 3 context lines; `unifiedRows` / `sideRows`; `rowOf`; `changeStarts`), word marks (`words.ts`, the only `diff` import; skipped over 500 chars or when over half the words differ), Diff bar (letter, `old → new` / "Conflict", All / Staged / Not staged when the Change is in both lists, `+a −d`, "N changes" then "change n of m", Unified / Side by side), side by side falling back to unified under 620 px with the note, Before | After images with sizes, `.hint` notes (binary, too large, submodule, mode, lossy, plain, "No changes left in this file" + Show file), fold rows that unfold on click. ⌥↓ / ⌥↑ step changes (wrapping); a new-side line number opens File view at that line. Find: `useFindInLines(find, setFind, lines, reveal, from)` in `src/reader/find/lines.tsx`, used by File and Diff views, matching through `useFoundInLines` (core `search_in_lines`); a hit in a fold unfolds it. Split header `File | Changes +a −d` (`Seg`, `src/reader/seg.tsx`, also now Markdown's Rendered / Source) when the file has a Change (`changeOf` in `git/changes.ts`). Changes overview and Git panel rows open the Diff with their `against` (Staged → staged, Not staged → notStaged, others → all); deleted rows open. Settings "Diff style" row. Tokens `--add-bg`, `--del-bg`, `--add-word-bg`, `--del-word-bg`.
- **Verified**: `build` — part A: `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test` (94 passed), `pnpm bindings`; part B (no Rust touched): `pnpm typecheck`, `pnpm lint`, `pnpm test` (29 passed), `pnpm build`, `check-docs.js` (0 failing), theme-token and highlighter seam greps clean, a throwaway run of `rows.ts` on sample hunks (untracked, deleted, insert, fold)
- **Tests changed**: `changes-overview.test.tsx` "clicking a change opens its whole Diff…": deleted rows are clickable now and rows open `view: "diff", against: "all"` (was: deleted row disabled, open without view). Split and Settings literals in other tests gained `view`, `against`, `style`, `diffStyle` (part A)
- **Shortcuts**:
  - Opened folds live in the Split (`useUnfolded`, keyed by file and `against`), so they survive File ↔ Changes flips but reset when the Split shows another file, not only when the Tab closes.
  - The 620 px fallback is measured with a `ResizeObserver` (`useNarrow`) rather than a CSS container query, so ⌥↓ and Find target the one list on screen.
  - A run folds when it is over 8 lines; the fold hides what is past the 3 context lines on each changed side (so a 9-line run between changes folds 3).
  - "Read N side by side" in the Changes overview now opens Diffs and includes deleted files.
  - No `binary` kind (part A): binary is a side's `FileContent`.
- **Gotchas**: `linesOf("")` is one empty line, so a missing or empty side is read as no lines (`textLines`). `window-view.md` sits exactly at its 400-word cap. Untracked files over ~1 MB: `added` counts every line while git-status leaves them uncounted.

## Protected
_Filled in by the protect step after the last mission._
