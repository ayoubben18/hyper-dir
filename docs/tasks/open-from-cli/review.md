# Post-Implementation Review: Open from CLI
**Reviewed**: 2026-12-14   **Scope**: missions 1–3 + protect / commits 091f7a7..55d0435

## Applied — safe fixes ✅ (commit a4e21bd)
- [slop-defender] `Target.file_project` duplicated `land` (a file's Project); derived from `land` in `shown_exactly_by` instead — src-tauri/src/window_view/reach.rs
- [slop-defender] the ready-view ternary was computed twice; computed once and passed to `useSearchOpen` — src/shell/shell.tsx

## Open — need your judgment ⬜
### [cleaner-architecture, via slop-defender] `registry_add` now has a side effect before refusing
- **Files**: src-tauri/src/registry/mod.rs (`registry_add` → `register`)
- **Why it matters**: for an already-registered Project whose Worktrees changed, `registry_add` now saves a Worktree refresh (and emits `RegistryChanged`) and still answers `alreadyRegistered`. Before, the refusal had no side effect. Harmless in practice (the refresh is what the watcher would do), but the command no longer reads as a pure refusal.
- **Suggested change**: keep it and say so in the command's doc, or have `registry_add` check `alreadyRegistered` before calling `register`.

## Clean lenses
- cleaner-architecture: no findings. Checked: reach, open_paths, registry::register, integrations against the deletion test and Placement.
- reusability-inspector: no findings. Checked: blocking::off_main, defineResource, registry refresh/save, worktree_files::within, external.rs, lifecycle helpers, .set-row classes.

## Checked, dropped
- [cleaner-architecture] `Reach` enum dispatch looks shallow, but the seam fixes `reach(app, Reach)` and always-on adds `lastUsed`.
- [slop-defender] `install_hd`/`uninstall_hd` returning a `Command` run by `run_admin`: the testability split UC6 relies on.
- [reusability-inspector] "not a Worktree of a registered Project" in `owner`, `registered_in`, `rooted`: `owner` was moved, not copied, and returns the Project.
- [reusability-inspector] inline `tauri::Error` → `CoreError` mapping: repo-wide pattern, not this diff's to fix.
- [reusability-inspector] `spawn_blocking` in `open_paths` beside `off_main`: fire-and-forget versus awaited.
