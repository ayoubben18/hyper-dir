# Tech stack

## Stack

Rust core in `src-tauri/`, React UI in `src/` (see ADR-0001). Exact pins; bump deliberately.

- **Shell:** Tauri 2.13.0 (`tauri`, `@tauri-apps/api`, `@tauri-apps/cli`); `tauri-build` 2. Rust edition 2024.
- **Core ↔ UI types:** `tauri-specta` =2.0.0-rc.30, `specta` =2.0.0-rc.29, `specta-typescript` =0.0.16. Generates `src/core/bindings.ts`.
- **Core:** `serde` 1, `serde_json` 1; `tauri-plugin-window-state` =2.5.1, `tauri-plugin-dialog` =2.9.0 (folder picker), `tauri-plugin-opener` =2.7.3 (Finder, links, terminal), `tauri-plugin-global-shortcut` =2.4.1 and `tauri-plugin-autostart` =2.7.0 (only in `always_on`), Rust only: no JS package or capability permission. Tauri features `tray-icon`, `image-png`.
- **Watching:** `notify-debouncer-full` =0.8.0 (behind `src-tauri/src/watch/`; `notify` 9 through its re-export).
- **Theme files:** `csscolorparser` =0.9.2 (colours), `fontdb` =0.24.0 (installed fonts).
- **Worktree files:** `base64` =0.23.1 (image `data:` URLs, in `worktree_files`).
- **Search:** `grep-searcher` =0.1.18, `grep-regex` =0.1.15, `grep-matcher` =0.1.10 (contents), `nucleo-matcher` =0.3.1 (fuzzy names, MPL-2.0 unmodified), `xxhash-rust` =0.8.21 `xxh3` (identical copies), only in `src-tauri/src/search/`.
- **Highlighting:** `shiki`, `@shikijs/core`, `@shikijs/engine-javascript`, `@shikijs/langs` 4.6.1, only in `src/reader/highlight/` (a Web Worker; Vite `worker.format: "es"`: one lazy chunk per grammar).
- **Word diff:** `diff` 9.0.0 (`diffWordsWithSpace`), only in `src/reader/diff/words.ts`; line diffs come from git.
- **Markdown:** `react-markdown` 10.1.0, `remark-gfm` 4.0.1, `rehype-raw` 7.0.0, `rehype-sanitize` 6.0.0 (+ `@types/hast` 3.0.5, dev), only in `src/reader/markdown/` (GitHub schema, `style` stripped; heading slugs built there).
- **UI:** `@tanstack/react-virtual` 3.14.34 (only in `src/reader/virtual-rows.tsx`); React 19.3.1, TypeScript 7.0.2 (typecheck only), Vite 8.4.2 + `@vitejs/plugin-react` 6.3.1, build target `safari16`.
- **File icons:** `material-icon-theme` 5.41.0 (MIT) SVGs, `src/file-icons/`.
- **Fonts:** `@fontsource/geist-sans`, `@fontsource/geist-mono` 5.3.1.
- **Lint/format:** Biome 2.6.10, `rustfmt`, `clippy`.
- **Tooling:** pnpm, Node 24 (Vitest requires `^24`).

## Entry Points

**Tauri commands** (registered in `src-tauri/src/bridge.rs`, return `CoreResult<T>`):
- `settings_get` → `Settings`; `settings_update(changes)` → `Settings`. `terminalApp` (empty = Terminal); `diffStyle` (`unified` · `sideBySide`) clears every Split's override; `searchHotkey` (`Ctrl+Alt+Space`; `null` = off); `launchAtLogin`; `zoom` (View›Zoom, %).
- `themes_get` → `Themes { revision, entries, light, dark }`; entries carry `status` (`ok` · `invalid` · `missing`), its `problems` lines, and `kind: null` for a file broken since launch.
- `theme_create_from_current(kind)` writes the shown Theme to a new file, revealed; `themes_open_folder`.
- `registry_get` → `Registry`; `registry_pick_folder` → folder path or `null` (native sheet); `registry_inspect(path)` → `Candidate` (Main worktree, name, Worktrees, resolution).
- `registry_add(path)`, `registry_remove(path)`, `registry_refresh` → `Registry`; inspect/add refuse a registered folder (`alreadyRegistered`); `open_paths`'s `registry::register` refreshes it.
- Groups (`registry/groups.rs`) → `Registry`: `registry_group_create(name, projects)`, `registry_group_rename(id, name)` (blank: `emptyName`), `registry_group_delete(id)`, `registry_move_project(project, to)`, `registry_move_group(id, before)`.
- `folder_list(worktree, folder)` → `Folder { revision, entries }` (`name`, `kind`, `ignored`; folders first, `.git` left out); paths confined, else `outsideWorktree` / `notRegistered`.
- `file_read(worktree, path)` → `ReadFile { revision, content }`, `content` `text { text, lossy, plain }` · `image { mime, base64 }` · `binary { size }` · `tooLarge { size }` · `missing`; a gone Worktree fails as `folderMissing` / `notRegistered`.
- `file_reveal(worktree, path)` reveals it in Finder; `files_exist(worktree, paths)` → `FilesExist { revision, exist }` (per path: a file inside the Worktree).
- `external_open(url)` opens an http, https or mailto link; other schemes fail as `unsupportedLink`.
- `worktree_open_terminal(worktree)` opens a registered Worktree in the Settings' terminal app.
- `file_diff_get(worktree, path, from, against)` → `FileDiff { revision, kind, old, new, hunks, added, removed, mode }`: `against` `all` · `staged` · `notStaged`; sides are `FileContent` or `null`; `kind` `changed` · `added` · `untracked` · `deleted` · `renamed { from }` · `conflicted` · `submodule { old, new }` · `modeOnly` · `noChanges`.
- `git_status_get` → `GitStatuses { revision, worktrees }`, every computed Worktree's `GitStatus { project, worktree, revision, checked, status, operation, commits }`; `git_status_refresh` recomputes every Worktree (answers arrive as events).
- `window_view_get` → the calling Window's `WindowView` (expanded folders, Tabs, Splits, focused Split, `visibility`, resolved `shown: [{ path, worktrees }]`, `sidebar`); `window_view_go(place)`, `window_view_pin(worktree, pinned)`, `window_view_open_group(id, open)`, `window_view_expand(worktree, folder, open)`, `window_view_open(target)`, `window_view_keep(file)`, `window_view_close_tab(file)`/`_tabs`, `window_view_split`, `window_view_close_split(split)`, `window_view_focus(split)`, `window_view_scrolled(split, top)`, `window_view_set_mode(split, mode)`, `window_view_split_view(split, { view?, against?, style? })` (`file` · `diff`; `style: null` follows Settings), `window_view_git(open?, worktree?)` → `WindowView`.
- `landing?: { worktree, folder, at }`, `addRequest?: { folder, at }` (set by `reach`), `menuRequest?: { action, at }` (`reach`'s `ask`): acted on once per `at`.
- `window_view_set_search(changes)` → `WindowView`: the Spotlight's `open`, `query`, `namesOnly`, `regex`, `matchCase`, `wholeWord` and `scope` (`all` · `project(path)` · `worktree(path)`), each optional.
- `window_view_hide(target)` / `window_view_show(target)` (`{ kind: project | worktree, path }`), `window_view_adopt(project, hiddenWorktrees)` → `WindowView`.
- `search_results` → the calling Window's `SearchResults { revision, run, seq, entries, status }`; `search_in_lines(lines, query)` → `found { matches }` · `invalidQuery { message }` (`query` is `{ text, regex, matchCase, wholeWord }`; offsets in UTF-16 units).
- `integrations_get` → `Integrations { revision, hd, quickAction }`, each `installed` · `notInstalled` · `elsewhere { target }`; `integrations_install` / `integrations_uninstall(integration)` → `Integrations` (fails: `notOurs`, `promptCancelled`).
- `always_on_get` → `AlwaysOn { revision, hotkey: off · active · refused, launchAtLogin: off · on · failed { message } }`; `app_hide`.
- `window_open(opening)` → the new Window's label; `opening` as in the Window view seam, checked against the Registry. `window_focus(label)` fronts a Window; `windows_get` → `Windows { revision, windows: [{ label, title }] }`.

**Events** (emitted to every Window, except `WindowViewChanged`, `SearchPatch` and `MenuRequested`, each to one Window):
- `SettingsChanged` after each saved update; `ThemesChanged` when a chosen Theme or a themes-folder file changes; `RegistryChanged` after each saved change; `IntegrationsChanged` after an install or uninstall; `AlwaysOnChanged` on a hotkey or Launch at login change.
- `WorktreeChanged { project, worktree, files, git, rescan }` when files under a Worktree (relative, gitignored left out unless followed) or its git state change; `rescan: true` with no files over ~1000 files or when the OS dropped events.
- `GitStatusChanged(GitStatus)` per computed Worktree status; at most 4 at once, one run each plus one queued; none for a Missing project.
- `WindowViewChanged` to one Window after a saved change to its view, a Registry change included.
- `WindowsChanged(Windows)` when a Window opens, closes or retitles.
- `SearchPatch { revision, run, seq, reset, ops }` to one Window as its search runs: ~50 ms batches, `reset` first; ops `upsert` · `remove` · `status`.
- `MenuRequested { action }` from the native menu (`settings` ⌘,, `newWindow` ⌘N, Edit › Find's `searchAll` ⌘⇧F, `searchProject` ⌘⌥F, `goToFile` ⌘P), to the focused Window (dropped when none). The hotkey's `toggleSearch { wasActive }` and the menu bar icon's actions come as `menuRequest`. Close Window is ⌘⇧W.

**Run events** (`lib.rs`): `ExitRequested` without a code (the last close) is prevented and `Reopen` with no Window showing → `reach(lastUsed)`, both in `window_view::on_run_event`; `Opened` (`hd`, Open With, Dock drops; `Info.plist` document types) → `open_paths`, held until setup: registers, then `reach` (refusals: `addProject`); see ADR-0002.

**Bundled resources** (`src-tauri/resources/` → `Contents/Resources/`): `hd` and the Quick Action `Open in hyper-dir.workflow`.

**pnpm scripts:**
- `pnpm tauri dev` — run the app (port 1420).
- `pnpm app:install` — build the unsigned `.app` into `/Applications/hyper-dir.app`.
- `pnpm bindings` — regenerate `src/core/bindings.ts` (debug launches too).
- `pnpm format` — Biome + `cargo fmt`.

## External Services

None: no network requests; the CSP allows `'self'`, `data:` images and inline styles. Markdown never loads remote images; web links open through `external_open`.

## Constraints

- Bundle identifier `dev.hyperdir.app`; changing it orphans Settings and the Registry.
- `settings.json`, `registry.json` and `window-views.json` (by Window label) in `~/Library/Application Support/dev.hyperdir.app/`, each a `store::Store` (`src-tauri/src/store.rs`): written atomically; an unreadable file is renamed `<name>.json.bad` and defaults load.
- User Themes: `*.json` in that folder's `themes/`, created at launch and watched; dotfiles skipped; without a watcher, read only at launch.
- Watching: every registered Project's Worktrees (hidden too), recursively, one 100 ms debounce; also a git common dir outside the Main worktree and a Missing project's parent folder. A change to git's worktree list, a HEAD or a Project's folder refreshes that Project.
- Git reads need the `git` CLI on `PATH` (the Xcode Command Line Tools), else fail as `gitMissing`.
- Windows are built only in `window_view/lifecycle.rs` (none in `tauri.conf.json`). Frames (position, size, maximized, fullscreen) restore per label through `tauri-plugin-window-state`; decorations and visibility never do.
- Overlay titlebar: every Window (`"windows": ["*"]`) gets `core:window:allow-start-dragging` and `core:window:allow-internal-toggle-maximize` (`src-tauri/capabilities/default.json`).
- `/usr/local/bin/hd`: a symlink to the bundled script via one admin prompt (`osascript`, paths as argv); a foreign `hd` is never touched. The Quick Action is copied into `~/Library/Services/`; only one whose `Info.plist` has `HyperDirQuickAction` is ours to replace or remove.
- Unsigned build, `.app` bundle only: no `.dmg`, no auto-update.
- Closing a Window drops its view; the last keeps it and the app runs on, Dock icon hidden; ⌘Q quits, keeping views. Launch at login: a LaunchAgent in `~/Library/LaunchAgents` passing `--login`: no Window opens.

## Testing

- **UI:** Vitest, files `src/**/*.test.{ts,tsx}`. DOM tests start with `// @vitest-environment happy-dom` and use `@testing-library/react`; the core is faked with `<CoreProvider core={fakeCore(seed)}>` (exemplar: `src/core/resource.test.tsx`).
- **Core:** `#[cfg(test)] mod tests` beside the code (exemplar: `src-tauri/src/store.rs`). Git tests use temp repositories with isolated config through `git::fixtures` (`src-tauri/src/git/fixtures.rs`); watcher tests use the real OS watcher (exemplar: `src-tauri/src/watch/mod.rs`). `committed_bindings_are_current` fails when `bindings.ts` is stale. `resources/hd`: `sh` with a stub `open` first on `PATH` (`hd_*` tests in `src-tauri/src/open_paths/mod.rs`).
- **Gate** (all must pass):
  - `pnpm typecheck` · `pnpm lint` · `pnpm build` · `pnpm test`
  - `cargo fmt --check --manifest-path src-tauri/Cargo.toml`
  - `cargo clippy --manifest-path src-tauri/Cargo.toml --all-targets -- -D warnings`
  - `cargo test --manifest-path src-tauri/Cargo.toml`
