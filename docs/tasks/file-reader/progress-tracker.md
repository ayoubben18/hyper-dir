# Task: File reader

**Status**: Completed
**Type**: Full-stack
**Created**: 2026-12-13
**Roadmap**: mac-daily-driver (depends on project-registry, worktree-watching)

## Problem
The app lists Projects and Worktrees but cannot show a single file: the Files panel and the reading area are placeholders.

## Outcome
In the Files panel the user expands Projects → Worktrees → folders, opens files in **Tabs** and up to three **Splits**, and reads highlighted code, images and rendered Markdown whose links open the files they name. The **Window view** (Tabs, **Preview tab**, Splits, expanded folders) comes back after a relaunch, and everything open follows changes on disk.

## Constraints / Notes
- Tree: folders listed when expanded, rows virtualized, folders first then files (case-insensitive). Gitignored entries shown dimmed; `.git` never listed. Expanding an ignored folder or opening an ignored file makes it a **Followed path** for that Window. A Missing project is marked and does not expand.
- Rail avatar click → Files panel, that Project expanded and scrolled into view (was: Projects panel). The Projects panel keeps its own reveal from the Projects panel itself.
- Reading limits (Worktree files seam): text ≤ 10 MB, uncoloured above ~1 MB; binary = NUL in the first 8 KB → "Binary file, <size>" + Reveal in Finder; over 10 MB → size note + Reveal; invalid UTF-8 decoded lossily with a note. Images png/jpg/jpeg/gif/webp/svg/ico/bmp/avif ≤ 20 MB as base64 `data:` URLs (CSP unchanged; SVG only ever in `<img>`).
- Every path from the UI is confined to a registered Worktree: `..`, absolute paths, symlinks leading outside and `.git/` fail as `outsideWorktree`.
- Tabs: one per (Worktree, path), in the titlebar, labelled `project › worktree › name`. A single click in the tree opens the Preview tab (italic), replaced by the next single click; a double-click, or following a link to it, keeps it. Clicking a Tab shows it in the focused Split, or focuses the Split already showing it. Closing a Tab closes its Split when more than one is open.
- Splits: 1–3, each with a header (crumb, Rendered/Source switch for Markdown, Split, Close). Opening "beside" adds a Split if fewer than 3, else uses the next one.
- A deleted file or a removed Worktree keeps its Tab; the Split says "Deleted from disk" / "Worktree no longer exists" and refills if it returns. A Project removed from the Registry closes its Tabs.
- Window view persisted per Window label in `window-views.json` (one Window until window-views): Tabs, Preview tab, Splits (Tab, Rendered/Source, top line), focused Split, expanded folders. Scroll is saved as a top line, debounced.
- Open target: `{ worktree, path, line?, where: here | beside, keep }`; `line` scrolls to and marks the line (code) or the block holding it (Markdown). Cross-project-search reuses it.
- Markdown: GFM; relative links and backticked paths that exist (relative to the file, then to the Worktree root; trailing `:line` honoured) open beside, ⌘-click opens here; `#heading` scrolls; http(s)/mailto open in the browser; missing targets struck through with "not found". Raw HTML sanitized: keep `details`/`summary`/`img`/`br`/tables; drop `script`, `iframe`, and strip `style` with its text. Mermaid and math show as code blocks.
- Find (⌘F) per Split over the whole file, smart case, "n of m", Enter / ⇧Enter. Amended 2026-12-13 by cross-project-search: matching moves to the core's `search_in_lines(lines, query)` over the lines the view shows (same matcher as search, Regex / Match case / Whole word); if Find lands first, it is built UI-side and cross-project-search moves it. Keys: ⌘W close Tab, ⌘\ split, ⌘1–⌘3 focus Split, ⌃Tab / ⌃⇧Tab cycle Tabs.
- Syntax colours: nine `--syn-<role>` tokens derived in `tokens.css` from Theme colours; Theme files gain no keys.
- Depends on worktree-watching as planned; its followed paths are set through `follow(window, worktree, paths)` on `worktree_watch`'s State, called by `window_view` (its tracker amended 2026-12-13).
- Outside the blast radius: `src/shell/projects-panel.tsx` and `add-project.tsx` are untouched apart from the rail no longer driving Reveal.

## Architecture
Fit, with two Core bridge additions and three new modules. Feature modules own their state behind the Core bridge, git goes through the Git seam and changes arrive as `WorktreeChanged`; the reader slots into that shape. Missing pieces: (1) resources that re-read when an event signals change (`stale`), and state owned by one Window (events `emit_to` it) — both added to the Core bridge rather than a second cache; (2) one confined reader of Worktree files in the core (new Worktree files seam); (3) the Window view as a core module with its own Store, so later tasks (window-views, open-from-cli, menu commands) change a view without the UI; (4) a Highlighter seam in the UI owning Shiki in a Web Worker. Target:

```
UI  Files tree ──useResource(folder)──┐        Reader (Tabs, Splits, Code/Image/Markdown, Find)
       │ window_view_expand            │          │ window_view_open …     useResource(file)
Core   window_view (Store, per Window) ──follow──▶ worktree_watch ──WorktreeChanged──▶ stale resources
       worktree_files (confine, list, read, exists) ──▶ Git seam (ignored) · Registry (Worktrees)
```
Unlocks: window-views adds Windows by key; cross-project-search opens results with the same open target; diff-viewer renders in a Split with the Highlighter.

## Placement
- `off_main` → extract from `src-tauri/src/registry/mod.rs` into `src-tauri/src/blocking.rs` (third caller arrives; flagged by worktree-watching) (mission 1)
- re-read on a signal, Window-scoped events → extend the Core bridge: `defineResource({ read, event, stale })`, `emit_to` for Window state, `tauriCore` listens through its own Window, core-wide revision counter (seam doc updated) (mission 1)
- confined listing / reading / existence / reveal → introduce `src-tauri/src/worktree_files/` (seam `docs/seams/worktree-files.md`); ignored marks reuse the Git seam's `Repository::ignored` (from worktree-watching); Worktree lookup reuses the Registry's state
- followed paths → reuse `worktree_watch`'s `follow(window, worktree, paths)` (amended upstream in worktree-watching)
- Window view → introduce feature module `src-tauri/src/window_view/` on `store::Store` (reuse), reacting to `RegistryChanged`, calling `worktree_watch` follow
- link opening (http/https/mailto) → extend the opener use already in `themes` by a small `src-tauri/src/external.rs` command `external_open(url)`; reveal reuses `tauri-plugin-opener`
- highlighting → adopt `shiki@4.6.1` behind the new Highlighter seam `src/reader/highlight/` (Web Worker, pure-JS engine), roles → `--syn-*` in `src/theme/tokens.css` (extend Theme tokens)
- Markdown → adopt `react-markdown@10.1.0` + `remark-gfm@4.0.1` + `rehype-raw@7.0.0` + `rehype-sanitize@6.0.0` inside `src/reader/markdown/` (only importer); heading slugs built there
- virtual rows → adopt `@tanstack/react-virtual@3.14.34`, wrapped once in `src/reader/virtual-rows.tsx` for the tree and the code view
- image bytes → `base64 =0.23.1` (already in Cargo.lock) inside `worktree_files`
- tree UI → introduce `src/files/` (replaces the Files placeholder in `src/shell/panels.tsx`); reader UI → introduce `src/reader/` (replaces the `.reader` hint in `src/shell/shell.tsx`; Tabs fill `[data-titlebar-slot]`)
- rail avatar → change `src/shell/rail.tsx` / `shell.tsx`: reveal the Project in Files

## Adopt or Build
Checked 2026-12-13 (full evidence: `sub-agents-outputs/adopt-or-build.md`).

| Piece | Verdict | Library | Why |
| --- | --- | --- | --- |
| highlighting | adopt | shiki@4.6.1 (+ @shikijs/langs, engine-javascript, core @4.6.1) | released 2026-12-07, 46.7M/wk, 0 advisories; CSS-variables theme, pure-JS regex engine (no CSP change), lazy grammars, chunked tokenizing with grammar state (1 MB TS: first 500 lines 13 ms) |
| ↳ | lost | highlight.js@11.12.0 · refractor@5.0.0 · prismjs@1.30.0 · @lezer/highlight@1.2.5 | no grammar-state continuation · unmaintained since 2025-03 · no ESM/types · archived repo, few languages |
| Markdown | adopt (override: Maintained on remark-gfm, accepted 2026-12-13) | react-markdown@10.1.0 + remark-gfm@4.0.1 + rehype-raw@7.0.0 | source lines survive raw HTML; links, images and inline code rewritable; remark-gfm unreleased since 2025-02, 0 advisories |
| ↳ | lost | markdown-it@15.0.3 · marked@18.4.1 · micromark@4.0.3 | HTML string + DOMPurify + task-list plugin glue · no line positions · rebuilds react-markdown |
| sanitizing | adopt (override: Maintained, accepted 2026-12-13) | rehype-sanitize@6.0.0 | only hast sanitizer; 0 advisories; spike: add `style` to `strip` |
| ↳ | lost | dompurify@3.5.1 | sanitizes strings, fits only markdown-it |
| heading ids | build | none | rehype-slug / github-slugger unmaintained; ~10 lines |
| virtual rows | adopt | @tanstack/react-virtual@3.14.34 | released 2026-12-10, 50.2M/wk, React 19 peer, headless |
| ↳ | lost | react-window@2.5.6 · virtua@0.56.0 | owns row markup, single maintainer · pre-1.0, single maintainer |
| binary check, MIME | build | none | one line / an extension `match` |
| lossy UTF-8 | covered | std | `String::from_utf8_lossy` |
| image bytes | covered | base64 =0.23.1 (in Cargo.lock) | data: URLs keep the CSP unchanged (user's choice) |

## UI Spec
Reference: `docs/prototypes/rail-git.html` (user-supplied design; prototype-ui skipped) — Files tree (`filesHTML`, `.root`, `.wtg`, `.tr`), titlebar Tabs (`.tabs`, `.tab.vis/.focus`), Splits (`.pane`, `.pane-h` crumb + actions, `.empty` chooser), code (`.code .l` with `.n` line numbers), Markdown (`.md`, `.flink`). Not in the prototype: Preview tab = the Tab title in italics; ignored rows use `--text-3`; the find bar sits at the top right of the Split body (input, "n of m", previous, next, close); notes (binary, too large, lossy, deleted, Worktree gone) are a `.hint` block with Reveal in Finder where it applies. Git status letters, change pills and diffs from the prototype are not built here.

## Missions
- [x] Mission 1: Groundwork — `off_main` extracted, Core bridge gains `stale` resources and Window events — verify: build
  - `src-tauri/src/blocking.rs`: `off_main` moved from `registry/mod.rs`; Registry calls it
  - core-wide revision counter for reads that are not Store state
  - `defineResource` accepts `stale(payload, args)` instead of `apply`: overlapping re-reads collapse, older revisions dropped
  - Window state: Rust side `emit_to(window label)`; `tauriCore().listen` goes through the current Window so it hears app-wide and its own Window's events; `fakeCore` unchanged
- [x] Mission 2: The tree, end to end — verify: build
  - install `@tanstack/react-virtual@3.14.34`; `virtual-rows.tsx` wrapper
  - `worktree_files`: `confine` (Registry lookup, canonical paths, new kinds `outsideWorktree`, `notRegistered`), `folder_list(worktree, folder)` with ignored marks from `Repository::ignored`, `.git` left out
  - `window_view`: `Store<WindowViews>` on `window-views.json` keyed by Window label; expanded folders; `window_view_get`, `window_view_expand(worktree, folder, open)`; `WindowViewChanged` to that Window; follow set per Worktree pushed to `worktree_watch`; entries of removed Projects dropped on `RegistryChanged`
  - UI: `folder` (stale on `worktreeChanged`) and `windowView` resources; `src/files/` tree (Projects → Worktrees → folders/files, flattened and virtualized, dimmed ignored, Missing project marked) in the Files panel
  - rail avatar → Files with that Project expanded and scrolled into view
  - `bridge.rs`, `pnpm bindings`; tech-stack (commands, events, `window-views.json`)
- [x] Mission 3: Reading code and images in Tabs and Splits — verify: build
  - install `shiki@4.6.1`, `@shikijs/langs@4.6.1`, `@shikijs/engine-javascript@4.6.1`, `@shikijs/core@4.6.1`; `base64 = "=0.23.1"`
  - `worktree_files`: `file_read` (text / image / binary / tooLarge / missing, limits), `file_reveal`
  - Highlighter seam `src/reader/highlight/`: worker, lazy grammars, 500-line chunks, `languageOf`; `--syn-*` roles in `tokens.css`
  - `window_view`: Tabs, Preview tab, 1–3 Splits, focus, top line; `window_view_open(target)`, `_keep`, `_close_tab`, `_split`, `_close_split`, `_focus`, `_scrolled`; ignored open files followed
  - UI `src/reader/`: Tabs in the titlebar slot, Splits with headers and the empty-Split chooser, virtualized code view with line numbers and open-at-line, image view, notes (binary, too large, lossy, deleted, Worktree gone, Reveal in Finder); `file` stale resource
  - tree single click → Preview tab, double-click → kept; keys ⌘W, ⌘\, ⌘1–⌘3, ⌃Tab / ⌃⇧Tab
- [x] Mission 4: Rendered Markdown with links between files — verify: build
  - install `react-markdown@10.1.0`, `remark-gfm@4.0.1`, `rehype-raw@7.0.0`, `rehype-sanitize@6.0.0`
  - `src/reader/markdown/`: GFM, sanitize schema (`details`/`summary` kept, `style` stripped), heading slugs, fenced code through the Highlighter, images through `file_read`
  - links: relative and backticked existing paths (`files_exist` in one batch, `:line`) open beside, ⌘-click here, `#heading` scrolls, missing struck through; `external_open(url)` for http(s)/mailto
  - Rendered / Source switch per Split (kept in the Window view); open-at-line lands on the block holding the line
- [x] Mission 5: Find in file — verify: build
  - ⌘F find bar per Split over the whole text (code: all lines, scrolling the virtual list to each match; Markdown: the rendered text), smart case, "n of m", Enter / ⇧Enter, Esc closes

## Mission Summaries
### Mission 1: Groundwork — `off_main` extracted, Core bridge gains `stale` resources and Window events
- **Files**: `src-tauri/src/blocking.rs` (new), `src-tauri/src/revision.rs` (new), `src-tauri/src/registry/mod.rs`, `src-tauri/src/lib.rs`, `src/core/resource.ts`, `src/core/tauri-core.ts`, `docs/seams/core-bridge.md`
- **Built**: `blocking::off_main(work)` (moved verbatim; the Registry imports it). `revision::next() -> u32`: process-wide `AtomicU32`, first value 1, for reads that are not `Store` state. `defineResource` takes either `apply(payload, args) => T` or `stale(payload, args) => boolean`; a `stale` hit re-reads through one queue per entry (a read in flight + at most one queued read, however many signals arrive), and `settle` drops anything not newer than the held `revision`. The first read goes through the same queue. `tauriCore().listen` now listens via `events[name](getCurrentWindow()).listen`, i.e. target `Window{label}`: it hears global `emit` and `emit_to(own label)`, not other Windows' `emit_to` (checked in tauri 2.13 `event/listener.rs` and `@tauri-apps/api` `window.js`; a bare `events[name].listen` targets `Any` and hears every Window's events). `fakeCore` unchanged.
- **Verified**: `build` — `pnpm typecheck`, `pnpm lint`, `pnpm build`, `pnpm test` (14 passed); `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test` (34 passed, bindings current, unchanged); core-bridge seam Check grep prints nothing; `check-docs` 0 failing. A throwaway `stale` resource typechecked with inferred payload and args.
- **Not verified**: the GUI app (Window-targeted listening only observable at runtime).
- **Integrates with**: Mission 2 — `folder`/`file` resources use `defineResource({ read, event: "worktreeChanged", stale })`, reads stamp `revision: revision::next()` (removing its `#[expect(dead_code)]`, which then fails until removed); `WindowViewChanged` is emitted with tauri-specta's `.emit_to(app, window.label())`; blocking commands use `crate::blocking::off_main`.
- **Shortcuts**: `revision::next` carries `#[expect(dead_code)]` until `worktree_files` calls it. No Rust `emit_to` helper: tauri-specta's `Event::emit_to` is already the one call, and nothing emits Window state until `window_view` (Mission 2).

### Mission 2: The tree, end to end
- **Files**: `package.json`/`pnpm-lock.yaml` (`@tanstack/react-virtual` 3.14.34); `src-tauri/src/worktree_files/{mod,confine,folder}.rs` (new), `src-tauri/src/window_view/{mod,view}.rs` (new), `error.rs`, `registry/project.rs`, `revision.rs`, `worktree_watch/mod.rs`, `lib.rs`, `bridge.rs`, `src/core/bindings.ts`; `src/core/{resource,worktree-files,window-view,index}.ts`; `src/reader/virtual-rows.{tsx,css}` (new); `src/files/{files-panel.tsx,rows.ts,files.css}` (new); `src/shell/{panels,shell,modes,icons,worktree-row}.tsx`; `docs/architecture/tech-stack.md`, `docs/seams/core-bridge.md`
- **Built**: `worktree_files::confine(app, worktree, path) -> CoreResult<Confined>` (Registry lookup via new `Registry::owner_of`; only `Normal` components; canonical root and canonical nearest existing ancestor, so missing tails are allowed; any `.git` component → `outsideWorktree`; unregistered → `notRegistered`; gone Worktree → `folderMissing`). `Confined` has private fields, accessors `project()`, `worktree()`, `relative()`, `path()`. `folder_list(worktree, folder)` → `Folder { revision: revision::next(), entries: [{ name, kind: folder|file, ignored }] }`, folders first then case-insensitive, `.git` dropped, marks from `Repository::ignored` (none when git fails). `window_view`: `WindowViewState { Store<WindowViews> on window-views.json, following: Mutex }`; `WindowView { revision, projects: { [project]: { open, folders: { [worktree]: string[] } } } }`, `""` = the Worktree's own row; revision = the file's revision at that view's last change. Commands take `WebviewWindow` (label from it): `window_view_get` (pushes Followed paths on a spawned thread), `window_view_expand_project(project, open)` (Missing → `folderMissing`), `window_view_expand(worktree, folder, open)` (confined; then follows that Worktree's ignored expanded folders, under `following`). `WindowViewChanged` via `.emit_to(app, label)`. `RegistryChanged::listen_any` drops removed Projects from every view, emits to each changed Window, and clears their follow sets. UI: `useResources(res, argsList)` (new in the Core bridge; `useResource` now calls it; opens new keys before closing gone ones), `folder` stale resource (same Worktree and rescan, git, a path directly inside, or any `.gitignore`), `windowView` resource. `VirtualRows({ count, estimate, rowKey, row, className, ref })` with handle `reveal(index)`, rows measured. `FilesPanel({ reveal })`: flattened rows (`rows.ts`: `shownFolders`, `treeRows`), ignored dimmed, Missing project marked and disabled. Rail avatar → Files, Project expanded and scrolled into view.
- **Verified**: `build` — `pnpm typecheck`, `pnpm lint`, `pnpm build`, `pnpm test` (14 passed); `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test` (34 passed, bindings current); worktree-files and core-bridge seam Checks print nothing; `check-docs` 0 failing. A throwaway test (removed) on a temp repo showed: `..`, absolute, `.git/config` and a symlink outside are refused; a missing path confines; an unregistered Worktree is refused; the listing is sorted with `dist/` marked ignored.
- **Not verified**: the GUI app (tree rendering, virtual scroll, rail reveal, `emit_to` reaching only its Window). No test edits were needed.
- **Integrates with**: Mission 3 — a file row click goes through `pickFile(row)` in `src/files/files-panel.tsx` (it only selects for now): call `window_view_open` there. The code view uses `VirtualRows` (`rowKey: (i) => i`; `reveal(index)` for open-at-line). Tabs/Splits extend `WindowView` in `window_view/view.rs` and change it through `WindowViews::change`; followed open files reuse `follow()` in `window_view/mod.rs` (extend its path set beyond expanded folders).
- **Shortcuts**: added `window_view_expand_project` (not in the plan) because Project rows need persisted expansion and the rail reveal expands one. `ProjectsPanel` keeps its `reveal` prop but `Sidebar` now passes `null` (the file stays untouched per the constraint); its reveal is dead until something inside the panel drives it. Each listing runs git twice (`Repository::discover` + `check-ignore`), unmeasured. Every `git: true` change re-reads all shown folders of that Worktree.

### Mission 3: Reading code and images in Tabs and Splits
- **Files**: `package.json`, `vite.config.ts` (`worker.format: "es"`); `Cargo.toml` (`base64`), `worktree_files/{mod,file}.rs`, `window_view/{mod,view}.rs`, `menu.rs`, `bridge.rs`, `src/core/{bindings,index,window-view,worktree-files}.ts`; `src/reader/{reader,tabs,split,file-view,code-view}.tsx`, `labels.ts`, `reader.css`, `highlight/{index,worker,protocol,roles,languages}.ts` (new); `virtual-rows.tsx`, `files-panel.tsx`, `shell.{tsx,css}`, `icons.tsx`, `tokens.css`; tech-stack, highlighter and worktree-files seam docs.
- **Built**: `file_read` → `ReadFile { revision, content: FileContent }`; a gone Worktree errors `folderMissing`/`notRegistered`. `file_reveal`. `WindowView` gains `tabs: Tab { project, file: TabFile { worktree, path }, preview }`, `splits: Split { tab, top, line }` (1–3), `focused`; rules in `WindowView::{open, keep, close_tab, split, close_split, focus, scrolled}`; Tabs' ignored files join Followed paths (`read_paths`). Highlighter: `highlight(text, language|null) → { line(index), subscribe, dispose }`, `languageOf`, role theme encoding roles as colours. UI: Tabs in the titlebar, Splits with crumb/Split/Close and chooser, `FileView` switches on `content.kind` (text → `CodeView`, image, notes with Reveal).
- **Verified**: `build` — full gate green (14 UI, 34 Rust tests), bindings current, seam Checks empty, check-docs 0 failing. Throwaway tests (removed): open/keep/close/split/drop rules; file kinds; TS roles across a chunk boundary. Main chunk 302 → 315 kB; worker 207 kB; ~240 grammar chunks (dist 9 MB).
- **Not verified**: the GUI app (rendering, keys, scroll restore, worker in WKWebView).
- **Integrates with**: Mission 4 — add a `markdown` case in `file-view.tsx` and `mode` to `Split`. Mission 5 — Find over `CodeView`'s `lines` via `VirtualRows.reveal`.
- **Shortcuts**: Close Window moved to ⌘⇧W so ⌘W reaches the reader. `size` is `f64` (specta forbids `u64`). A removed Worktree's Tab refreshes only on a watcher event.

### Mission 4: Rendered Markdown with links between files
- **Files**: `package.json` (react-markdown 10.1.0, remark-gfm 4.0.1, rehype-raw 7.0.0, rehype-sanitize 6.0.0, dev `@types/hast` 3.0.5); `external.rs` (new), `error.rs`, `lib.rs`, `bridge.rs`, `worktree_files/{mod,file}.rs`, `window_view/{mod,view}.rs`, `bindings.ts`, `src/core/{worktree-files,window-view,index}.ts`; `src/reader/markdown/{index.tsx,elements.tsx,tree.ts,links.ts,markdown.css}` (new), `top-line.ts`, `use-highlighting.ts` (extracted from `code-view.tsx`), `file-view.tsx`, `split.tsx`, `reader.css`, `highlight/{index,languages}.ts`; tech-stack, worktree-files and highlighter seam docs.
- **Built**: `files_exist(worktree, paths) -> FilesExist { revision, exist: bool[] }` (outside → false), `filesExist` stale resource; `external_open(url)` (http/https/mailto, else `unsupportedLink`); `Split.mode` + `window_view_set_mode`. `MarkdownView` calls `Markdown()` in a memo; plugin `readerTree` slugs headings, stamps `data-line`/`data-end`, marks the line's block, collects link paths.
- **Verified**: `build` — full gate green (14 UI, 34 Rust), bindings current, seam Checks empty, check-docs 0 failing. Throwaway render test (removed): sanitizing, slugs, task lists, link resolution, mark.
- **Not verified**: the GUI app.
- **Integrates with**: Mission 5 — Find walks text nodes under `article.md` inside `.md-scroll`; code lines via `linesOf`.
- **Shortcuts**: a bare `[x](file.md:12)` loses its href to sanitizing (looks like a scheme); folder links read as "not found"; `source` tags dropped; main chunk 315 → 672 kB (not lazy-loaded).

### Mission 5: Find in file
- **Files**: `src/reader/find/{index,match,find-bar,rendered}.ts(x)` (new), `split.tsx`, `file-view.tsx`, `code-view.tsx`, `markdown/index.tsx`, `reader.tsx` (comment), `reader.css`, `shell/icons.tsx` (`up`, `down`), `theme/tokens.css` (`--found-bg`, `--found-current-bg`).
- **Built**: `findInLines(lines, query) -> Match[]` (`{ line, start, end }`, from 0, UTF-16; smart case via an escaped `RegExp`), the one matcher cross-project-search swaps for `search_in_lines`. Find state `{ query, asked }` lives in `SplitPane`, tied to its file (another file closes it); ⌘F in the focused Split opens/refocuses. `FindBar` (n of m, ↑ ↓ ×, Enter / ⇧Enter wrap, Esc closes and restores focus); `useCurrentMatch`. Code: every line matched, `<mark>`s cut into Tokens, `VirtualRows.reveal`. Markdown: text nodes grouped by block element, Ranges painted with `CSS.highlights` (`::highlight(found)`), re-found on DOM mutation, current scrolled into the upper third.
- **Verified**: `build` — `pnpm typecheck`, `lint`, `build`, `test` (14 passed); seam Checks empty; no Rust touched; no test edits.
- **Not verified**: the GUI app.
- **Shortcuts**: matches inside a closed `<details>` count but are not shown; without the Highlight API only the current match is selected; no match cap.

## Protected
- UC1 Every UI path is confined → Worktree files seam, through `within(&Registry, …)` (what `confine` calls with the app's Registry) · `src-tauri/src/worktree_files/confine.rs`
  red: dropped the `.git` check → "confined to …/app/.git/config"; ignored the outside-root result of `strip_prefix` → "confined to …/outside/secret" (`..` and the symlink); Registry lookup → first Project → the unregistered Worktree confined; kept only the existing ancestor → `left: "docs"`, `right: "docs/new/plan.md"` · green after restore
  limit: removing the `Normal`-components check alone stays green: `..` and absolute paths are also caught by the canonical root check (defence in depth, not a defect)
- UC2 Folder listing → `folder::list` on a git fixture repo · `src-tauri/src/worktree_files/folder.rs`
  red: let `.git` through → `.git` first in `left`; sorted by name with case → `Zeta` before `alpha`; inverted ignore marks → `dist`/`notes.log` unmarked, the rest marked · green after restore
- UC3 Reading a file → `file::read` · `src-tauri/src/worktree_files/file.rs`
  red: NUL probe over the whole file → "matches!(…late.txt…, Text)" failed; `plain` never set → "assertion failed: plain"; `lossy: false` → `left: ("a�b", false)`; text limit raised → TooLarge assertion failed; NotFound not mapped → `Err CoreError { kind: Io, … }`; `png` mime unmatched → "not an image" · green after restore
- UC4 Window view rules → `WindowView` / `WindowViews::drop_projects` · `src-tauri/src/window_view/view.rs`
  red: Preview tab never replaced → `[("a.rs", true), ("b.rs", true)]`; an open file pushed a new Tab → 4 Tabs, `c.rs` twice; beside past three → `[a, b, d]` not `[d, b, c]`; close_tab never closed its Split → `[d, None, c]`; mode kept across files → `left: Source`; dropped Tabs left shown → `[Some("a.rs"), Some("lib.rs")]` · green after restore
- UC5 Links leaving the app → `external::allowed` (the scheme check `external_open` runs before opening) · `src-tauri/src/external.rs`
  red: any scheme allowed → panics on `file:///etc/hosts`; case-sensitive compare → panics on `HTTP://example.com` · green after restore
- UC6 Stale resources → Core bridge `defineResource({ stale })` + `useResource`, with `fakeCore` and the `file` resource · `src/core/resource.test.tsx`
  red: re-read on every signal → "expected 2 to be 1"; never re-read → "expected 'read 1' to be 'read 2'"; no queue (a read per signal) → "length of 2 but got 4"; no revision check → "expected 'older' to be 'newer'" · green after restore
- UC7 Markdown is safe and links resolve → `MarkdownView` with `fakeCore` · `src/reader/markdown/markdown-view.test.tsx`
  red: sanitizing removed → "expected <script></script> to be null"; `style` not stripped → text contains "display: none"; `details` dropped from the schema → "expected undefined to be 'More'"; ⌘ ignored or `line` dropped → `opened` differs; missing target not struck → "expected undefined to be 'gonenot found'" · green after restore
  limit: no fenced code in the fixtures, so the Highlighter worker never starts (nothing stubbed)
- UC8 Find matching → `findInLines` · `src/reader/find/match.test.ts`
  red: always ignore case → 4 matches for "Find"; never ignore case → 2 of 4; query not escaped → `a.b` matches `a+b` too; first match per line only → 2 of 4 · green after restore

No defects found. Counts: Rust 34 → 43, UI 14 → 21; full gate green.
