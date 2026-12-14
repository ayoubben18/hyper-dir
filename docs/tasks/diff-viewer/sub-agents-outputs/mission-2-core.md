# Mission 2, part A: core and data contract

Everything below is built, green and uncommitted on `feat/diff-viewer`. Part B builds the UI on it.

## Files

- `src-tauri/src/git/diff.rs` (new): `Against`, `Rev`, `Blob`, `Diff`, `Hunk`, `ModeChange`, `SubmoduleMove`; parser for `git diff --raw -p -z -U0`.
- `src-tauri/src/git/mod.rs`: `Repository::blob`, `Repository::diff`, `DIFF_SAFETY` (shared with `status`'s numstat), helpers `verified`, `head_or_empty_tree`; four repo tests.
- `src-tauri/src/file_diff/mod.rs` (new): `file_diff_get`, `FileDiff`, `DiffKind`; one test.
- `src-tauri/src/content.rs`: `line_count(bytes) -> u32` extracted (`worktree_files::line_count` calls it).
- `src-tauri/src/worktree_files/mod.rs`: exports `read`; `confined_in` is `pub(crate)` under `cfg(test)`.
- `src-tauri/src/settings/mod.rs`: `DiffStyle`, `Settings.diff_style`, `SettingsChanges.diff_style`.
- `src-tauri/src/window_view/{view.rs,mod.rs,lifecycle.rs}`: Split `view` / `against` / `style`, `SplitView`, `OpenTarget.view` / `.against`, `set_view`, `clear_styles`, command `window_view_split_view`, `SettingsChanged` listener.
- `src-tauri/src/bridge.rs`, `lib.rs`: registration. `src/core/bindings.ts` regenerated.
- `src/core/file-diff.ts` (new), `src/core/worktree-files.ts` (exports `touches`), `settings.ts`, `window-view.ts`, `index.ts`.
- Test fixtures: `view: "file", against: "all", style: null` on every Split literal; `diffStyle: "unified"` on every Settings literal.
- Docs: `docs/seams/git.md` Interface (blob, diff, safety invariant), `docs/architecture/tech-stack.md` (`file_diff_get`, `window_view_split_view`, `diffStyle`). NOT done: `docs/seams/window-view.md` is at its 400-word cap; it doesn't yet mention Split `view` / `against` / `style`, `window_view_split_view` or that a `diffStyle` change clears overrides. Compact it and add these, or leave them for sync-architecture.

## Contract (TypeScript, from `src/core`)

```ts
type Against = "all" | "staged" | "notStaged";        // all = last commit → working tree
type SplitView = "file" | "diff";                      // "diff" is labelled "Changes"
type DiffStyle = "unified" | "sideBySide";

type FileDiff = {
  revision: number;
  kind: DiffKind;
  old: FileContent | null;   // null: no old version (added, untracked) or not read (submodule, noChanges)
  new: FileContent | null;   // null: no new version (deleted) or not read
  hunks: Hunk[];             // git's -U0 ranges, in order
  added: number;             // sum of hunk newLines  (= git-status counts)
  removed: number;           // sum of hunk oldLines
  mode: ModeChange | null;   // { old: "100644", new: "100755" }, alone or beside changes
};
type DiffKind =
  | { kind: "changed" } | { kind: "added" } | { kind: "untracked" } | { kind: "deleted" }
  | { kind: "renamed"; from: string } | { kind: "conflicted" }
  | { kind: "submodule"; old: string | null; new: string | null }   // full shas
  | { kind: "modeOnly" } | { kind: "noChanges" };
type Hunk = { oldStart: number; oldLines: number; newStart: number; newLines: number };
// FileContent (unchanged): text { text, lossy, plain } | image { mime, base64 } | binary { size } | tooLarge { size } | missing
```

Hunk semantics: lines count from 1. `oldLines` removed starting at `oldStart`, `newLines` added starting at `newStart`. When a count is 0, its start is the line before the run (`@@ -6,0 +7,2 @@` adds new lines 7 and 8 after old line 6). An untracked text file gets one hunk `{0,0,1,n}`. An empty file gets none.

Rendering rules: take `kind` first (`submodule`, `modeOnly` and `noChanges` are notes). Then each side's `FileContent`: text on both sides means rows; `image` means Before | After; `binary` means "Binary file changed, a → b" with each side's `size`; `tooLarge` means a size note for that side. The core already applies git's binary verdict: when git found a file binary (a NUL byte, or a `binary` / `-diff` attribute such as `package-lock.json -diff`), a text side arrives as `binary { size }` and `hunks` is empty. Images stay `image`. A side is never `missing`: an absent side is `null`.

### Resource and commands

```ts
import { fileDiff, type FileDiffArgs, useResource } from "../core";
type FileDiffArgs = { worktree: string; path: string; from: string | null; against: Against };
const state = useResource(fileDiff, { worktree, path, from, against });
```

- `fileDiff` is a `stale` resource on `worktreeChanged`. It reads again when `change.worktree === worktree` and one of these holds: `rescan`, `git` (the index or HEAD moved), or `files` touching `path` or `from`. "Touching" means the path itself or a folder holding it. Each read carries a fresh `revision`.
- `from` is the Change's `from` (git-status `Change.from`) for a rename, otherwise `null`. It only matters for `all` / `staged`.
- `commands.fileDiffGet(worktree, path, from, against)`.
- `commands.windowViewSplitView(split, view, against, style)` → `WindowView`. It always sets all three. Pass the Split's current values for the ones you aren't changing. `style: null` follows the Setting.
- `commands.windowViewOpen({ worktree, path, line?, where, keep, view?, against? })`. A missing `view` means `"file"`, a missing `against` means `"all"`. The Split showing the Tab, even one already shown, switches to `view`. `against` is set only when `view` is `"diff"`. So tree and link opens (no `view`) flip a Split back to File, and Changes overview and Git panel rows pass `view: "diff"` and their `against`. Opening a different file in a Split resets `view`, `against` and `style` to their defaults, as `mode` already resets.
- Split (`WindowView.splits[i]`) now has `view: SplitView`, `against: Against` and `style: DiffStyle | null`.
- Settings: `settings.diffStyle`. Change it with `settingsUpdate({ diffStyle })`. When the value changes, the core clears `style` on every Split in every view, and each affected Window gets `windowViewChanged`. A Settings change that keeps the same diffStyle clears nothing. The Settings panel row is not built (part B).

## Behaviour and gotchas

- **Conflicted:** always last commit → working tree, whatever `against` is. `kind: conflicted`, and the markers show as added lines.
- **Untracked:** git lists nothing for it. The core says `untracked` when the file is not in the index and is on disk, unless `against` is `staged`, which gives `noChanges`. An untracked file that git ignores also reads as `untracked`.
- **noChanges:** git lists no change, and the file isn't untracked. Show "No changes left in this file" and Show file.
- **Renames:** pass `from` with `all` or `staged`. git pairs the two files only when it scores them as one rename, the same scoring status uses. Unpaired, `path` is diffed alone and usually reads as `added`. For `notStaged`, `from` is ignored.
- **Branch with no commits:** `all` and `staged` compare against the empty tree. Files in the index read as `added`.
- **Untracked counts:** `added` counts every line of any untracked text file. git-status leaves untracked files over ~1 MB uncounted (`line_count` stops at `PLAIN_LIMIT`), so those two can differ.
- **Lossy text forced to binary:** its `size` is the decoded text length, so it is near but not exact.
- **Submodule:** `hunks`, `added` and `removed` carry git's `Subproject commit` lines, 1/1, the same as numstat. Show the note, not rows. A `-dirty` suffix is stripped from shas.
- **Type change** (symlink ↔ file): `changed` with `mode`. The hunks are the delete section followed by the add section.
- **Cost:** about 4 to 8 git processes per read (ls-files -u, rev-parse HEAD, diff, then rev-parse + cat-file for each blob side). Each run also does the config query from `run.rs`. Measured as fine in tests, not profiled in the app.
- **Security:** every run goes through `git/run.rs`, which keeps fsmonitor and repository filter drivers off. `diff` adds `--no-ext-diff --no-textconv` (the shared `DIFF_SAFETY` constant, also used by status's numstat), plus `--no-color`, `--submodule=short` (`diff.submodule=log` would read the submodule repository), `--inter-hunk-context=0` (the `diff.interHunkContext` config would merge hunks) and `--literal-pathspecs`. Blobs are read with `cat-file blob <oid>`: no `--textconv`, no `--filters`. Index blobs use `:0:path`, so `:/text` and `1:path` can't be misread. Test: `a_diff_never_runs_an_external_diff_or_textconv_from_the_repository_config`.
- **Paths:** git gets the path as the UI sent it (Tab paths are already resolved). Both `path` and `from` are confined first.

## Checks run (all green)

`cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test` (94 passed, 11 of them new), `pnpm bindings` (then `committed_bindings_are_current` passes), `pnpm typecheck`, `pnpm lint`, `pnpm test` (29 passed), `node .ab-method/scripts/check-docs.js` (0 failing). The seam check greps (git, worktree-files, core bridge) are clean.

## Shortcuts, named

- `DiffKind` has no `binary` variant. Binary is a property of a side's content, because a binary file can also be added, deleted or renamed. The brief listed `binary` as a kind, and this deviation is deliberate.
- `window-view.md` was not updated because of its word budget (see Files).
