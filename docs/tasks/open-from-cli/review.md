# Post-Implementation Review: Open from CLI
**Reviewed**: 2026-12-14   **Scope**: missions 1–3 + protect / commits 091f7a7..55d0435

## Applied — safe fixes ✅ (commit a4e21bd)
- [slop-defender] `Target.file_project` duplicated `land` (a file's Project); derived from `land` in `shown_exactly_by` instead — src-tauri/src/window_view/reach.rs
- [slop-defender] the ready-view ternary was computed twice; computed once and passed to `useSearchOpen` — src/shell/shell.tsx

## Open — need your judgment ⬜
### ✅ [cleaner-architecture, via slop-defender] `registry_add` now has a side effect before refusing
- **Files**: src-tauri/src/registry/mod.rs (`registry_add` → `register`)
- **Why it matters**: for an already-registered Project whose Worktrees changed, `registry_add` now saves a Worktree refresh (and emits `RegistryChanged`) and still answers `alreadyRegistered`. Before, the refusal had no side effect. Harmless in practice (the refresh is what the watcher would do), but the command no longer reads as a pure refusal.
- **Suggested change**: keep it and say so in the command's doc, or have `registry_add` check `alreadyRegistered` before calling `register`.
- **Resolved** in e2306b0: `registry_add` adds through `Registry::add`, whose refusal saves nothing (test `a_refused_update_saves_nothing`); `register` stays for `open_paths`.

## Clean lenses
- cleaner-architecture: no findings. Checked: reach, open_paths, registry::register, integrations against the deletion test and Placement.
- reusability-inspector: no findings. Checked: blocking::off_main, defineResource, registry refresh/save, worktree_files::within, external.rs, lifecycle helpers, .set-row classes.

## Checked, dropped
- [cleaner-architecture] `Reach` enum dispatch looks shallow, but the seam fixes `reach(app, Reach)` and always-on adds `lastUsed`.
- [slop-defender] `install_hd`/`uninstall_hd` returning a `Command` run by `run_admin`: the testability split UC6 relies on.
- [reusability-inspector] "not a Worktree of a registered Project" in `owner`, `registered_in`, `rooted`: `owner` was moved, not copied, and returns the Project.
- [reusability-inspector] inline `tauri::Error` → `CoreError` mapping: repo-wide pattern, not this diff's to fix.
- [reusability-inspector] `spawn_blocking` in `open_paths` beside `off_main`: fire-and-forget versus awaited.

## Architecture sync
Applied in place (check-docs green): `worktree_files::within` in the worktree-files seam; window-view Status `lastUsed`, `Launch` introducing (Check empty); `addProject` fallback order; `folder` Openings in `CONTEXT.md` Relationships; the `hd` test pattern in tech-stack Testing.

Resolved ✅:
- ✅ **`registry_add` doc** — moot: the refresh was not kept; tech-stack updated in e2306b0. (Was: if the refresh-before-refusal above is kept, reword to "refreshes a registered Project's Worktrees, then refuses it as `alreadyRegistered`".)
- ✅ **always-on seam vs lost events**: this task found that an event sent to a Window that just opened is lost (why `landing` and `addRequest` are stamped view state). always-on plans `MenuRequested { toggleSearch }` after `reach(lastUsed)`, and names `open(everything)`, which `window_view` doesn't export (`reach(show(everything))` always opens). Decide in always-on's planning; optionally a window-view invariant "requests to one Window are stored in its view and stamped `at`, never emitted". **Resolved** in ac598ec (always-on): requests go in the view as `menuRequest`, stamped `at`; `window_view::open` is exported.
- ✅ **ADR candidate**: `hd` transport is `open -a` → `RunEvent::Opened` (no socket, no deep link, nothing back to the terminal), installed as a `/usr/local/bin` symlink through one admin prompt → `/domain-model`. **Resolved** (docs/close-open-findings): ADR-0002, linked from tech-stack's Run events.

## PR review
Seams 1 · Rules 2 · Security 0 (PR #11).

Applied ✅:
- [rules + security] `open_paths::opening_for` handed `reach` absolute folder and file paths; `worktree_files::within` refuses them, so `hd <subfolder|file>` registered the Project and opened nothing (the failure is dropped by design). Now Worktree-relative; UC3 asserts the relative shape — 481c39a
- [seams] window-view seam listed `addProject` as its own entry point and left out its last fallback (a new Window); folded into the `reach` line, paths noted relative — next commit

Open ⬜:
- none new; the two items above are resolved.

Checked, dropped:
- [rules] `ProjectsPanel`'s optional `addRequest?`: `projects-panel.test.tsx` renders it without the prop.
- [security] all changed files clean: osascript paths only in argv, `ln` without `-f`, only `file://` URLs, openings confined through `within`.
