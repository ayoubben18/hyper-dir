# Task: Project registry

**Status**: In dev
**Type**: Full-stack
**Created**: 2026-12-12
**Roadmap**: mac-daily-driver (depends on app-foundation)

## Problem
The app-foundation shell has no Projects. Every reading feature (tree, git status, search) needs to know which codebases the user registered and which Worktrees each one has.

## Outcome
From the Projects panel the user adds a Project by choosing its folder (native picker or a typed path), sees the Worktrees git found, and confirms. The Registry lists every Project with its Worktrees, survives a relaunch, refreshes its Worktrees on launch and on Refresh, and removes a Project on confirm. Each Project gets a coloured avatar in the rail. Every Window sees the same Registry.

## Constraints / Notes
- Stored in `~/Library/Application Support/dev.hyperdir.app/registry.json`, same atomic write and `.bad` fallback as Settings. Each Project keeps its last-known Worktrees so launch shows them before git answers.
- A Project's identity is its canonical Main worktree path. Its name is the folder name; when two names collide, both show their parent folder (`client/web`, `server/web`).
- Each new Project takes the next of the prototype's six identity colours, cycling; avatar initials come from the name.
- A subfolder or linked worktree resolves to the repository's Main worktree, and the add card says so ("x is a worktree of app; adding app").
- Refused with a message: not a git repository, bare repository, folder missing, already registered (names the Project), git not installed (points at Xcode Command Line Tools).
- Worktrees are detected at registration, on launch, and on Refresh (one button in the Projects panel, all Projects). One Project failing doesn't stop the others. Automatic detection is worktree-watching's job.
- Missing project: keeps its last-known Worktrees, shows a "Folder missing" badge and Remove, and comes back on the next refresh that finds the folder.
- Remove asks inline first; files on disk are never touched.
- The folder picker opens from the core (`tauri-plugin-dialog`, Rust only); the UI never imports a plugin's JS.
- Typed paths: `~` expanded, trailing slashes trimmed.
- Projects stay in registration order; reordering is not in scope.
- Out of scope here: hide and show, including the prototype's "untick a Worktree to add it hidden" (window-views); the "Find new worktrees automatically" Setting (worktree-watching).
- Outside the blast radius, for later: none.

## Architecture
Fit. app-foundation's target already expects one Rust feature module per concern, registered in `bridge.rs`, each with a live resource in `src/core/`. The Registry is the next feature module. Two pieces are new: the Git seam, the one place that runs the `git` CLI (git-status and worktree-watching reuse it), and a `store` module, because the Registry would be the second copy of Settings' persisted-file code. This task starts once app-foundation has landed.

## Placement
- persisted JSON file → extract `src-tauri/src/store.rs` from `src-tauri/src/settings/` (load with defaults, atomic write, `.bad` fallback, revision); point Settings at it (mission 1)
- running git → introduce `src-tauri/src/git/` (seam: `docs/seams/git.md`, design B "typed Repository handle") (mission 2)
- Registry → introduce feature module `src-tauri/src/registry/` (state, persistence through `store`, commands, `RegistryChanged` event to every Window), registered in `bridge.rs` (mission 3)
- `registry` resource → extend the Core bridge (one more resource of the documented shape; no gate)
- folder picker → adopt `tauri-plugin-dialog@2.9.0` (crate only) inside `src-tauri/src/registry/` (checked 2026-12-12, see ## Adopt or Build)
- identity colours → reuse `--p1`…`--p5` from the Theme stylesheet (app-foundation M2, `ThemeColors`); extend `src/theme/tokens.css` with only the derived `--p6: color-mix(in srgb, var(--p2) 45%, var(--p4))` (`rail-git.html:100`). `Project.colour` is a slot 1–6 the UI maps to `var(--pN)`, never a hex value
- Projects panel, add card, rail avatars → build in the shell from the prototype's markup and styles

## Adopt or Build
Checked 2026-12-12.

| Piece | Verdict | Library | Why |
| --- | --- | --- | --- |
| Native folder picker | adopt | tauri-plugin-dialog 2.9.0 (crate only) | official; released 2026-11-30, ~13.3M recent downloads, no OSV advisories, Apache-2.0/MIT, requires tauri ^2.13 ✓ (app pins 2.13.0). Called from Rust, so the JS package is not needed |
| ↳ | lost | rfd 0.18 directly | what the plugin wraps; direct use means handling the macOS main-thread rule ourselves |
| Reading worktrees | build (ADR-0001) | `git worktree list --porcelain -z` | ADR-0001 picks the git CLI; the porcelain format is a few line types |
| ↳ | lost (ADR-0001) | gix / git2 | a git library is ruled out by ADR-0001 |
| Registry storage | reuse | `store` (extracted from Settings) | same file rules as Settings |

## UI Spec
Design supplied: `docs/prototypes/rail-git.html` (prototype step skipped). Copy its Projects panel and add card (`projectsHTML`, `addCardHTML`, `.pm*`, `.addc`, `.fo` styles), not its code.
- Projects panel: "Add project" primary button, "N projects registered" line, Refresh button, then one card per Project: avatar, name, path, Worktree rows (branch or "detached at <sha>", Locked badge, path), "Remove from list" with the inline confirm. A Missing project's card is dimmed with a "Folder missing" badge.
- Add card, step 1: "Choose folder…" (native picker) plus a path field; "Find worktrees" runs inspection. Errors show in the card.
- Add card, step 2: "Found N worktrees" listing them (no checkboxes), the resolve note when the folder was resolved, "Add <name>" and "Back".
- Rail: one avatar per Project under the Projects button, in its identity colour; clicking opens the Projects panel scrolled to that card (file-reader later points it at the tree).
- Files panel keeps its empty line, now with an "Add project" button that opens the add card.

## Missions
- [x] Mission 1: Store — extract the persisted JSON file from Settings — verify: build
  - `src-tauri/src/store.rs`: typed load with defaults (unknown fields ignored, missing ones defaulted), atomic write, unreadable file kept aside as `.bad`, revision counter
  - Settings loads and saves through it; Settings behaviour unchanged
- [x] Mission 2: Git seam — `Repository::discover` and `worktrees()` — verify: build
  - `src-tauri/src/git/`: runner (read-only env per the seam doc, timeout, stderr into `git_failed`), `git_missing` detection
  - `Repository::discover`: subfolder or linked worktree → Main worktree, canonical path; `not_a_repository`, `bare_repository`, `folder_missing`
  - `worktrees()`: parse `git worktree list --porcelain -z` into `Worktree { path, head, locked, main }`, prunable entries left out
- [x] Mission 3: Registry end to end — add, refresh, remove, shared and persisted — verify: build
  - `src-tauri/src/registry/`: `Registry { projects, revision }`, each `Project { path, name, colour, worktrees, missing }` with `colour` a slot number 1–6 (never a hex value); persisted through `store`; name collisions resolved with the parent folder; next colour slot, cycling
  - commands: `registry_get`, `registry_pick_folder` (tauri-plugin-dialog), `registry_inspect(path)` → candidate (Main worktree, name, Worktrees, resolved-from note, already-registered), `registry_add(path)` (discovers again, never trusts the UI's candidate), `registry_remove(path)`, `registry_refresh()`; `RegistryChanged` emitted to every Window after save
  - refresh on launch and on `registry_refresh`, off the main thread, Projects independent; folder gone → `missing`, back → cleared
  - `registry` resource in `src/core/`; `fakeCore` seed for it
  - `--p6` in `tokens.css` as `color-mix(in srgb, var(--p2) 45%, var(--p4))`; `--p1`…`--p5` come from the Theme stylesheet; avatars map `colour` slot N to `var(--pN)`; Projects panel, add card (two steps), remove confirm, Missing badge, Refresh; rail avatars; "Add project" in the Files panel

## Mission Summaries
### Mission 1: Store — `store::Store<T>` owns one persisted JSON file and its in-memory copy; Settings runs on it
- **Built**: `src-tauri/src/store.rs` (new): `trait Persisted: Serialize + DeserializeOwned + Default + Clone { fn revision_mut(&mut self) -> &mut u32 }` and `Store<T: Persisted>` with `open(path) -> Self` (never fails: missing file → defaults, unreadable → renamed `<name>.json.bad`, defaults), `current() -> T`, `update(change: impl FnOnce(&mut T) -> CoreResult<()>) -> CoreResult<T>` (change applied to a copy under the lock, revision bumped, atomic write via `.json.tmp` + rename, then the copy becomes current; a failing change or write changes nothing). `src-tauri/src/settings/mod.rs`: `SettingsState(Store<Settings>)`, `Settings: Persisted`, `Settings::with` (which bumped the revision) replaced by `Settings::apply(&mut self, SettingsChanges)`; `settings_update` goes through `Store::update` and still emits `SettingsChanged` after the save. `src-tauri/src/settings/store.rs` deleted. `lib.rs` registers `mod store;`.
- **Decisions / shortcuts**: the store, not the caller, bumps `revision` and holds the Mutex, so Registry (mission 3) should be `RegistryState(Store<Registry>)`, `impl Persisted for Registry`, give `Registry` `#[serde(default)]` + `Default`, and do refusals (already registered) inside the `update` closure by returning `Err(CoreError)` so the check is atomic with the write. Run git work (refresh) outside `update`, then merge its result in one `update`. File path is chosen by the caller (`Store::open(dir.join("registry.json"))`).
- **Tests**: moved the three file tests from `settings/store.rs` to `store.rs` over a private `Sample` type: `unreadable_file_is_kept_aside_and_the_value_starts_from_defaults`, `missing_fields_take_defaults_and_unknown_fields_are_ignored`, and `saved_settings_load_back_unchanged` → `an_update_bumps_the_revision_and_loads_back_unchanged` (now goes through `update`, so it also covers the revision bump). Edited `settings::tests::an_update_changes_only_the_named_fields_and_bumps_the_revision` → `changes_set_only_the_named_fields` (revision stays 3; the bump moved to the store). `cargo fmt --check`, `cargo clippy --all-targets -D warnings` clean; `cargo test` 8 passed (bindings unchanged); `pnpm typecheck`, `pnpm lint` clean; `pnpm test` 8 passed.

### Mission 2: Git seam — `git::Repository` resolves any folder to its Main worktree and lists its Worktrees through the `git` CLI
- **Built**: `src-tauri/src/git/mod.rs` (new): `pub struct Repository` with `discover(path: &Path) -> CoreResult<Repository>`, `main_worktree(&self) -> &Path` (canonical), `worktrees(&self) -> CoreResult<Vec<Worktree>>` (Main first, then linked in git's order); both run `git worktree list --porcelain -z` and take the entry marked `main`. `src-tauri/src/git/run.rs` (new): the only spawn of `git` — `git --no-pager -C <folder> ...` with `GIT_OPTIONAL_LOCKS=0`, `GIT_TERMINAL_PROMPT=0`, `LC_ALL=C`, inherited `GIT_DIR`/`GIT_WORK_TREE` removed, stdin null, pipes drained on threads, 20s timeout (std only: `try_wait` poll, kill on deadline; no crate added). `src-tauri/src/git/worktree.rs` (new): `Worktree { path: PathBuf, head: Head, locked: bool, main: bool }`, `Head::Branch { name }` (short name) | `Head::Detached { sha }` serialized `#[serde(tag = "kind", rename_all = "camelCase")]` → TS `{ kind: "branch", name } | { kind: "detached", sha }`; derives `Debug, Clone, PartialEq, Serialize, Type`; the porcelain parser drops prunable entries and the bare entry. `error.rs`: `CoreError::new(kind, message)` and kinds `GitMissing`, `NotARepository`, `BareRepository`, `FolderMissing`, `GitFailed` (serialized camelCase like `io`/`ipc`: `gitMissing`, …). `lib.rs`: `mod git;`. `src/core/bindings.ts` regenerated (new kinds only). `docs/seams/git.md`: Head notation and kind spellings synced to the code.
- **Decisions / shortcuts**: errors — `folderMissing` (path, or later the Main worktree, does not exist; `worktrees()` returns it once the folder is gone, so refresh can set `missing`), `notARepository` (also for a path that is a file), `bareRepository` (also a linked worktree of a bare repo), `gitMissing` (spawn NotFound, or the macOS `/usr/bin/git` shim failing with `xcrun: error:`; message points at `xcode-select --install`), `gitFailed` (git's trimmed stderr, or a timeout). "Resolved from": the Registry canonicalizes the input itself (`fs::canonicalize`) and compares it with `main_worktree()`; if they differ and the input equals some `worktrees()` entry's `path`, it was a linked worktree ("x is a worktree of app"), otherwise a subfolder. Git reports worktree paths already realpath'd (`/tmp` → `/private/tmp`). Calls block; run them off the main thread, outside `Store::update`. **Remove** `#[allow(dead_code, unused_imports)]` on `mod git;` in `lib.rs` when the Registry starts calling it.
- **Tests**: `git::worktree::tests` — `reads_branches_detached_heads_and_locks_and_leaves_out_prunable_entries`, `a_bare_repository_has_no_main_worktree` (parser only). Manually checked with a throwaway test (removed) against temp repos: main, subfolder, linked worktree, locked detached worktree, `.git` folder, `../g/./app` all → Main worktree with 3 Worktrees (prunable left out); bare → `bareRepository`; plain folder → `notARepository`; missing path → `folderMissing`; unborn repo → `Branch { main }`; this repo's `src-tauri` → `/Users/ayoub/coding/hyper-dir`; Main folder moved away → `worktrees()` `folderMissing`, back → Ok; `PATH=/nonexistent` → `gitMissing`. `cargo fmt --check`, `cargo clippy --all-targets -D warnings` clean; `cargo test` 10 passed (after `pnpm bindings`); `pnpm typecheck`, `pnpm lint` clean; `pnpm test` 8 passed; git seam Check prints nothing.

### Mission 3: Registry end to end — `registry` feature module + resource; Projects panel, add card, rail avatars
- **Built**: `src-tauri/src/registry/mod.rs` (new): `RegistryState(Store<Registry>)` on `app_config_dir()/registry.json`; `setup` opens it and refreshes on a spawned thread; commands `registry_get`, `registry_pick_folder` (sheet on the calling `WebviewWindow`, `blocking_pick_folder` inside `spawn_blocking`) → `string | null`, `registry_inspect(path)` → `Candidate { path, name, worktrees, resolvedFrom, alreadyRegistered }`, `registry_add(path)` (discovers again, refuses inside `Store::update`), `registry_remove(path)`, `registry_refresh()`; `RegistryChanged(Registry)` emitted after every save. All git and the picker run via `off_main` (`tauri::async_runtime::spawn_blocking`); refresh runs one scoped thread per Project, merges by path in one `update`, and saves/emits only when something changed. `registry/project.rs` (new): `Registry { projects, revision }` (`Persisted`), `Project { path, name, colour, worktrees, missing }`, `add` (next colour = last Project's slot % 6 + 1), `remove`, `apply(refreshed)`, `name_for`, names recomputed on add/remove (`parent/folder` while folder names collide). `registry/folder.rs` (new): `typed_folder` (trim, trailing `/`, `~`/`~/` expanded, relative refused), `discover` (Main worktree, Worktrees, `ResolvedFrom::LinkedWorktree | Subfolder { folder }`), `refresh` (Worktrees, `Missing` on `folderMissing`, `None` on any other failure). `error.rs`: `AlreadyRegistered` (`alreadyRegistered`). `git/worktree.rs`: `Worktree`/`Head` derive `Deserialize` (persisted). `git/mod.rs`: unused `Head` re-export dropped. `lib.rs`: `#[allow]` on `mod git` removed, `mod registry`, `tauri_plugin_dialog::init()`, `registry::setup`. `bridge.rs`: 6 commands + `RegistryChanged`. UI: `src/core/registry.ts` (`registry` resource; types `Registry`, `Project`, `Candidate`, `Worktree`, `Head`, `ResolvedFrom`); `src/shell/projects-panel.tsx` (panel, cards, inline remove confirm, Missing badge, Refresh, `Reveal` scroll), `add-project.tsx` (two steps, resolve note, refusals in the card), `avatar.tsx` (`data-colour` N → `--pc: var(--pN)`, initials of the first two words), `worktree-row.tsx`, `plural.ts`, `projects.css`; `rail.tsx` avatars (click → Projects panel scrolled to the card); `panels.tsx` Files "Add project" (opens the add card); `shell.css` `.btn:disabled/.primary/.danger`, `.side-action`; `tokens.css` `--radius-l`, `--p6`; `icons.tsx` folder/branch/check/plus/refresh/remove/lock.
- **Decisions / shortcuts**: `tauri-plugin-dialog = "=2.9.0"` resolved as pinned (pulls `rfd 0.18.0`, `tauri-plugin-fs 2.8.0`); no dialog permission added to `capabilities/default.json` (Rust-side call needs none). New error kind `alreadyRegistered`; a relative typed path is refused as `folderMissing` with a "type the full path" message. `registry_inspect` does not refuse an already-registered folder: it returns `alreadyRegistered: true` (with the registered name) and the card shows the refusal; `registry_add` refuses with `alreadyRegistered`. Refresh failures other than a missing folder (git missing, not a repo any more) keep the last-known state silently. A Project's `name` is stored and recomputed on add/remove. Picking a folder fills the path field and runs inspection straight away. `fakeCore` needed no change: tests seed `registryGet` like any command. Not done: no flash highlight on reveal; paths shown absolute (no `~`).
- **Tests**: added `registry::project::tests::{colliding_folder_names_show_their_parent_until_one_is_removed, colours_follow_the_last_project_and_cycle_after_six}`, `registry::folder::tests::a_typed_path_has_its_tilde_expanded_and_trailing_slashes_trimmed`. Manually checked with a throwaway test (removed) on temp repos: linked worktree and subfolder resolve to the Main worktree with the right `ResolvedFrom`; re-adding refuses "web is already registered"; `client/web` + `server/web` names; bare/plain/missing refused; moving a folder away → `missing` with Worktrees kept, back → cleared. `pnpm bindings`; `cargo fmt --check`, `cargo clippy --all-targets -D warnings` clean; `cargo test` 13 passed; `pnpm typecheck`, `pnpm lint` clean; `pnpm build` ok; `pnpm test` 8 passed; `pnpm tauri build --bundles app` ok; release binary launched 6s without panic; all three seam Checks print nothing.

## Protected
_Filled in by the protect step after the last mission._
