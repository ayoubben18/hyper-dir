# Task: Open from CLI

**Status**: In dev
**Type**: Full-stack
**Created**: 2026-12-13
**Roadmap**: mac-daily-driver (depends on project-registry, window-views)

## Problem
To read a folder in hyper-dir the user switches to the app, adds the Project by hand and opens a Window for it. From a terminal or Finder there is no way in.

## Outcome
`hd <path>` in a terminal, a Finder Quick Action "Open in hyper-dir", Finder's Open With and a drop on the Dock icon all open the path in a Window: the folder is registered first when it isn't, and a Window already showing exactly that comes to the front instead of a duplicate.

## Constraints / Notes
- Transport: `hd` is a shell script bundled in the `.app` that runs `open -a hyper-dir <absolute paths>`; macOS delivers the paths as Tauri's `RunEvent::Opened` (cold launch or running). No socket, no deep-link plugin. Nothing returns to the terminal from the app.
- `hd` pre-checks each path (exists, inside a git repository via `git rev-parse`), prints the failure and exits 1; no argument means the current directory. The git check is advisory, a named exception in `docs/seams/git.md`; a bare repository passes it and is refused by the core in the add card.
- Path → Opening: Main worktree → `project`; linked Worktree → `worktree`; subfolder → `folder(worktree, folder)` (that Worktree, folder expanded and scrolled into view); file → `file` (kept Tab); several Projects → `group`; any other mix of several paths → one Window per path.
- Reuse: `window_view::reach` (Window view seam). An `everything` Window never matches.
- Unregistered folders are registered first (the Registry resolves a subfolder or linked Worktree to its Main worktree), and show in `everything` Windows as newcomers.
- Failures (not a repository, bare, git missing — Finder paths skip the script's checks): a Window comes to the front with the Projects panel's add card filled with that path; its own inspection shows the refusal. With several paths, the rest still open.
- Install, in Settings › "Command line and Finder": `hd` as a symlink at `/usr/local/bin/hd` to the bundled script, created through one macOS admin prompt; the Quick Action workflow copied into `~/Library/Services/`. Each has Install / Uninstall and a status (installed · not installed · `hd` points elsewhere). Uninstall removes only what points at this app.
- The app declares it opens folders and files (Info.plist document types), which gives Finder's Open With and Dock drops.
- Outside the blast radius: none.

## Architecture
Fit. window-views already makes `window_view` the only opener of Windows and names open-from-cli as a caller; the Registry already resolves any folder to its Project. The gap is one entry point: `open` is "always new" (the popover's meaning), and outside callers need "the Window showing this, or a new one, then land on the folder or file". That goes inside `window_view` as `reach` (seam design gate, option B picked 2026-12-13), so the matching rule sits next to the visibility it reads and always-on can reuse it.

```
hd · Quick Action · Open With · Dock ──open -a──▶ RunEvent::Opened ──▶ open_paths
open_paths: registry::register (if needed) → Opening per path → window_view::reach ──▶ focus or open, then land
            refusal ──AddProjectRequested{path}──▶ that Window's add card
```

## Placement
- Opened paths → introduce `src-tauri/src/open_paths/`: buffers `RunEvent::Opened` until setup is done, classifies each path, registers, picks the Opening, calls `window_view::reach`; refusals emit `AddProjectRequested { path }` to the reached or focused Window
- registration from the core → extract `registry::register(app, path)` from the `registry_add` command (both call it); it returns the Registry's own discovery (the Project, the Worktree the path is in, `ResolvedFrom`) and the existing Project when already registered, so `open_paths` never re-derives Worktree or subfolder (critique-plan 2026-12-13). A file resolves through its parent folder
- match-or-open and landing → extend `window_view` with `reach` and `Opening::folder` (seam `docs/seams/window-view.md`, updated 2026-12-13); landing reuses `window_view_expand` and `window_view_open` + keep from file-reader
- add card prefilled from the core → extend `src/shell/add-project.tsx` / `projects-panel.tsx` through `useCoreEvent('AddProjectRequested')`
- `hd` script and Quick Action workflow → introduce `src-tauri/resources/hd` and `src-tauri/resources/Open in hyper-dir.workflow/`, bundled with `bundle.resources`
- install / uninstall / status → introduce `src-tauri/src/integrations/` (symlink through `osascript … with administrator privileges`, copy into `~/Library/Services/`)
- folder and file document types → extend `src-tauri/tauri.conf.json` / a merged `src-tauri/Info.plist`
- Settings section → extend `src/shell/settings-panel.tsx`
- No new packages; adopt-or-build not run (open-file delivery is Tauri's `RunEvent::Opened`, the rest is a symlink, a file copy and a shell script).

## UI Spec
Hand-written (tweak to existing UI; prototype-ui skipped). Settings panel gains a "Command line and Finder" section in the panel's existing row style: row "`hd` command" with status text and Install / Uninstall button; row "Finder Quick Action" likewise. Install errors (prompt cancelled, write failed) show under the row. The add card gains no new UI: it opens with the path filled and runs inspection.

## Missions
- [x] Mission 1: Reach a Window for a target — verify: build
  - `window_view`: `Opening::folder(worktree, folder)` (visibility as `worktree`); `reach(app, Reach::show(Opening))` (seam `Reach`; always-on adds `lastUsed`): find the matching view per the seam rule, focus it or call `open`, then land (`folder` expanded up to the folder and scrolled into view; `file` opened as a kept Tab)
  - UI: the Files tree scrolls a landed folder into view (reuse the rail-avatar reveal)
  - `bridge.rs`, `pnpm bindings` if a type changed
- [x] Mission 2: Open paths from outside the app — verify: build
  - extract `registry::register(app, path)` returning the discovery (Project, Worktree, `ResolvedFrom`; existing Project when registered); `registry_add` calls it and keeps its `alreadyRegistered` refusal
  - `open_paths`: `RunEvent::Opened` in `lib.rs`'s run loop, buffered until `window_view::setup` has run; per path: `registry::register` (a file through its parent), map the discovery to an Opening, group Projects, `window_view::reach`; a refusal → `AddProjectRequested { path }` to that Window
  - UI: `useCoreEvent('AddProjectRequested')` opens the Projects panel's add card with the path filled and inspects it
  - Info.plist document types for folders and files (Open With, Dock drop)
  - `src-tauri/resources/hd`: absolute paths, `.` default, exists + `git rev-parse` checks, `open -a hyper-dir`
- [ ] Mission 3: Install `hd` and the Quick Action from Settings — verify: build
  - `src-tauri/resources/Open in hyper-dir.workflow/` (Finder files and folders, runs `open -a hyper-dir "$@"`); both resources in `bundle.resources`
  - `integrations`: `integrations_get` → status of each; `integrations_install(kind)`, `integrations_uninstall(kind)`; `hd` through one admin prompt, never touching a `/usr/local/bin/hd` that points elsewhere
  - Settings section per the UI Spec
  - tech-stack: commands, events, resources, the `/usr/local/bin/hd` and `~/Library/Services` constraints

## Mission Summaries
### Mission 1: Reach a Window for a target
- **Files**: `src-tauri/src/window_view/reach.rs` (new), `window_view/{mod,lifecycle,view}.rs`, `src/core/bindings.ts`, `src/files/files-panel.tsx`, `src/shell/shell.tsx`, `src/shell/projects-panel.tsx`, `docs/seams/window-view.md`, `docs/architecture/tech-stack.md`
- **Built**: `reach.rs` owns `Opening` (moved from `lifecycle.rs`) and a private `Target` (an Opening checked against the Registry: its visibility, a file's Project, where it lands), with the matching rule `shown_exactly_by` (visibility equals what opening the target gives; a `file` also matches `only_projects([its Project])`; a target hiding no Project, `everything`, never matches). `reach` focuses the first match and lands there through `change` + `follow`, else `lifecycle::open(app, target.seed())`; `window_open` now goes through `reach::open`, and `lifecycle::open` takes a seeded `WindowView`. Landing: `folder` → `WindowView::land_on` (Project row open, folder and every ancestor expanded, extracted from the old seed code) and sets `WindowView.landing = { worktree, folder, at: revision::next() }`; `file` → `WindowView::open` with a kept `OpenTarget` (place `here`). The UI learns through the stored view, not an event (an event to a Window still loading is lost): `landing` is serialized to the UI but `skip_deserializing`, so a relaunch never lands again. `Shell`'s `useLanding` turns each new `at` into a folder `Reveal` and shows Files; `Reveal` is now `{ kind: "project", path } | { kind: "folder", worktree, folder }`, and the tree waits for the landed folder's row (listings load), selects it and scrolls it in through the rail reveal's `list.reveal(index)`.
- **Verified**: `build` — `cargo fmt --check` ok; `cargo clippy --all-targets -D warnings` ok; `cargo test` 95 passed (incl. `committed_bindings_are_current`); `pnpm bindings` diff only adds `Landing`, `WindowView_Serialize.landing?` and the `folder` doc; `pnpm typecheck`, `pnpm lint`, `pnpm build` ok; `pnpm test` 37 passed; window-view and core-bridge seam greps clean; `check-docs` 0 failing
- **Tests changed**: none (`landing` is optional in TS, so no WindowView literal needed it)
- **Integrates with**: `window_view::reach(app: &AppHandle, reach: Reach) -> CoreResult<String>` (the label); `pub enum Reach { Show(Opening) }`; `Opening::{Everything, Project { path }, Worktree { path }, Folder { worktree, folder }, File { worktree, path }, Group { paths }}` (folder/file paths relative to the Worktree, or absolute inside it: `confine` handles both). `reach` builds native Windows: call it off the main thread (as `window_open` does with `off_main`). To emit to the reached Window: `SomeEvent(..).emit_to(app, label.as_str())` (as `change` does with `WindowViewChanged`); note a Window `reach` just opened may not be listening yet.
- **Shortcuts**: `#[expect(dead_code)]` on `Reach` and `reach`, `#[expect(unused_imports)]` on `pub use reach::{Reach, reach}` in `window_view/mod.rs` — all "used by open_paths, mission 2"; Mission 2 must remove them. `projects-panel.tsx` only narrowed its `reveal` check to the new union (Sidebar still passes it `null`).
- **Gotchas**: an event emitted to a freshly opened Window is lost before its UI listens — Mission 2's `AddProjectRequested` to a Window `reach` just opened needs the same care (stored state or a delayed/acknowledged emit). Matching is by exact stored visibility: a Window whose user hid or showed anything since it opened no longer matches, and a new one opens.

### Mission 2: Open paths from outside the app
- **Files**: `src-tauri/src/open_paths/mod.rs` (new), `src-tauri/src/lib.rs`, `src-tauri/src/registry/{mod,folder}.rs`, `src-tauri/src/window_view/{mod,reach,lifecycle,view}.rs`, `src-tauri/Info.plist` (new), `src-tauri/resources/hd` (new, executable), `src/core/{bindings,index,window-view}.ts`, `src/shell/{shell,panels,projects-panel,add-project}.tsx`, `docs/seams/window-view.md`, `docs/architecture/tech-stack.md`
- **Built**: `registry::register(app, folder) -> CoreResult<Registration { project, worktree, resolved_from, already_registered }>`: discovers, adds a new Project, or refreshes a registered one's Worktrees (saved only when they changed); `registry_add` calls it and keeps its `alreadyRegistered` refusal. `folder::discover` now also returns `worktree`, the deepest Worktree containing the folder. `lib.rs` switched to `.build(ctx)` + `.run(..)`; on macOS `RunEvent::Opened` → `open_paths::opened` (only `file://` URLs), buffered in `OpenPathsState` (managed on the Builder, so it exists before setup) until `open_paths::setup`, called last in setup. Each batch runs on `spawn_blocking`, one at a time (a Mutex), so two deliveries for one target never open two Windows. Per path: `canonicalize` (missing → refusal), a file registers through its parent; Main worktree → `project`, linked → `worktree`, subfolder → `folder(worktree, folder)`, file → `file(worktree, path)`; two or more Projects only → one `group` (deduped). Refusals go last, so that card ends in front, as `Reach::AddProject { folder }` (the folder, the parent for a file, the path itself when missing): fronts `lifecycle::frontmost` (focused, else any open, else the last Window's stored view, rebuilt by `lifecycle::front`), else opens `everything`, and sets `WindowView.add_request = { folder, at }`. UI: `Shell` runs one `useEachNew` per stamped field (`landing`, `addRequest`, replacing `useLanding`), opens the Projects panel's add card and passes the request down; `AddProject` takes `folder?`, keyed by `at`, fills and inspects it on mount, so its own refusal shows. `Info.plist`: `CFBundleDocumentTypes` `public.folder` and `public.data`, role Viewer, rank Alternate. `hd`: `.` default, `./` prefix for relative args (so `-x` and `-` are paths), absolute folder via `cd -P -- … && pwd -P` (parent + basename for a file), exists and `git -C … rev-parse --is-inside-work-tree` exit status (a bare repository passes), git missing reported, every failure listed on stderr then exit 1 with nothing opened; else `exec open -a hyper-dir` with the absolute paths.
- **Verified**: `build` — `cargo fmt --check` ok; `cargo clippy --all-targets -D warnings` ok; `cargo test` 95 passed (incl. `committed_bindings_are_current`); `pnpm bindings` diff only adds `AddRequest`, `WindowView_Serialize.addRequest?` and `registry_add`'s doc; `pnpm typecheck`, `pnpm lint`, `pnpm build` ok; `pnpm test` 37 passed; git, window-view, core-bridge, worktree-files seam greps clean; `check-docs` 0 failing; `plutil -lint Info.plist` ok; `sh -n` and `shellcheck -s sh` on `hd` clean; `hd` run against a stub `open` on PATH: no arg, a subfolder, a file with a space, `-x`, `-dash dir`, `../…/sub/`, a bare repository (passes), `-` / missing / non-repository / `/` (exit 1, message), `-h` (usage, exit 2).
- **Tests changed**: none.
- **Not verified**: real delivery (`open -a`, Finder Open With, a Dock drop) needs a bundled app: whether Opened comes before or after setup at a cold launch is handled both ways but not observed; the Info.plist merge into the bundle; the rebuilt last Window in `lifecycle::front`.
- **Integrates with**: Mission 3 adds `bundle.resources` for `resources/hd` and the workflow (not added here); in the bundle the script is `hyper-dir.app/Contents/Resources/hd` (from Rust: `app.path().resource_dir()?.join("hd")`; check the path Tauri gives a `resources/` entry — it may keep the `resources/` prefix). `hd` names the app by name (`open -a hyper-dir`), so it works through a symlink without locating itself. The Quick Action runs the same `open -a hyper-dir "$@"` and lands in `open_paths`.
- **Shortcuts**: the planned `AddProjectRequested { path }` event is stored state instead (`WindowView.addRequest { folder, at }`, `skip_deserializing` like `landing`), since an event to a Window that just opened is lost; reached through a new `Reach::AddProject` rather than an emit. Mission 1's `#[expect(dead_code)]` / `#[expect(unused_imports)]` removed. A `reach` failure after registration (Project removed meanwhile, a path under `.git`) is dropped silently: nothing returns to the caller and the app has no log.
- **Gotchas**: `frontmost` prefers the focused Window, but when `hd` runs from a terminal hyper-dir is not active, so no Window is focused and any open one is picked; `always_on`'s `lastUsed` should replace it. `reach` used to `focus` a matched view's Window, a no-op when the last Window was closed (its view stays stored); it now goes through `lifecycle::front`, which builds it again. `register` on an already-registered Project saves its fresh Worktrees, so `registry_add` on one now refreshes it before refusing. `hd`'s git check runs on the folder holding a file, and on a `.git` folder it passes (git says `false`, exit 0); the core decides.

## Protected
_Filled in by the protect step after the last mission._
