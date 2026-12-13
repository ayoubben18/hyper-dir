# Roadmap: Mac daily driver

**Created**: 2026-12-10
**Status**: In dev

## Objective
hyper-dir is the app kept open all day on the user's Mac: every part of the Rail prototype (`docs/prototypes/rail-git.html`) works on real projects (Registry, Worktrees, tree, code and Markdown reading, Splits, search across Projects, Changes and diffs, Git panel, hide and show), with multiple Windows, custom Themes and always-on behaviour. Built on Tauri (see ADR-0001) so it can later ship to Windows and Linux.

## Tasks
- [x] **app-foundation** — Tauri 2 + React + TypeScript app: the Rail window shell (native titlebar, rail, sidebar, reading area), core ↔ UI command and event conventions, built-in light and dark Themes with a "follow system" setting that picks between them, persisted settings, an installable `.app` build
      depends-on: []
      plan: ✅ planned      status: done
- [x] **project-registry** — register a Project from a folder, detect its Worktrees with git at registration and on refresh, remove from the Registry; the Registry persists and is shared by every Window
      depends-on: [app-foundation]
      plan: ✅ planned      status: done
- [ ] **worktree-watching** — watch every registered Worktree's files (respecting .gitignore) and its git dir (index, HEAD, refs, worktree list), publish both as one event stream that the tree, git status and open files react to, and pick up new or removed Worktrees from it
      depends-on: [project-registry]
      plan: ✅ planned      status: pending
- [ ] **file-reader** — the tree (Projects → Worktrees → files, virtualized), read-only file viewing: highlighted code (likely adopt Shiki), rendered Markdown with links between files (likely adopt), tabs and up to three Splits, held in a Window view from the start (one Window until `window-views`)
      depends-on: [project-registry, worktree-watching]
      plan: ✅ planned      status: pending
- [ ] **git-status** — per Worktree: branch, ahead/behind upstream, staged / not staged / untracked Changes, per-file status letters, recent commits; the Changes overview and the Git panel; refreshes on watcher events
      depends-on: [project-registry, worktree-watching, file-reader]
      plan: ✅ planned      status: pending
- [ ] **diff-viewer** — read a changed file's diff in a Split, unified or side by side (likely adopt a diff renderer)
      depends-on: [file-reader, git-status]
      plan: ✅ planned      status: pending
- [ ] **window-views** — multiple Windows, each with its own Window view (visible Projects and Worktrees, hide and show; tabs and Splits already live there), all restored on relaunch
      depends-on: [file-reader]
      plan: ✅ planned      status: pending
- [ ] **cross-project-search** — live scan of file names and contents across the Window's visible Projects (ripgrep's libraries, streamed results), Search scope to one Project or one Worktree, identical files across Worktrees grouped, open a result at its line
      depends-on: [window-views]
      plan: ✅ planned        status: pending
- [x] **custom-themes** — user Theme files (colours and fonts; look only, no branding), hot-reloaded, picked in Settings
      depends-on: [app-foundation]
      plan: ✅ planned      status: done
- [ ] **always-on** — launch at login, a global hotkey that opens search from any app, keep running in the menu bar when the last Window closes
      depends-on: [window-views, cross-project-search, open-from-cli]
      plan: ✅ planned      status: pending
- [ ] **open-from-cli** — `hd <path>` command and a Finder action that register the folder if needed and open it in a Window
      depends-on: [project-registry, window-views]
      plan: ✅ planned      status: pending

## Not yet specified
- Plugins — wanted, but what a first plugin does is unknown. Until then the core keeps clean internal seams; graduates once a first real plugin is named.

## Out of scope
- Windows and Linux builds, signing and auto-update — past this destination; the stack keeps them possible.
- Editing files and git writes (stage, commit, push) — hyper-dir is a reader.
- An AI agent inside the app.
- An on-disk search index — search is a live scan (ADR-0001).
