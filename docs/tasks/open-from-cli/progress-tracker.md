# Task: Open from CLI

**Status**: Validated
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
- [ ] Mission 1: Reach a Window for a target — verify: build
  - `window_view`: `Opening::folder(worktree, folder)` (visibility as `worktree`); `reach(app, Reach::show(Opening))` (seam `Reach`; always-on adds `lastUsed`): find the matching view per the seam rule, focus it or call `open`, then land (`folder` expanded up to the folder and scrolled into view; `file` opened as a kept Tab)
  - UI: the Files tree scrolls a landed folder into view (reuse the rail-avatar reveal)
  - `bridge.rs`, `pnpm bindings` if a type changed
- [ ] Mission 2: Open paths from outside the app — verify: build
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
_Filled in as each mission completes._

## Protected
_Filled in by the protect step after the last mission._
