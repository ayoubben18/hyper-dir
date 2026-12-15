# Window view

**Interface:**
- One **Window view** per **Window**. `window_view_get` reads it; each change saves, emits `WindowViewChanged` to it only, re-derives Followed paths.
- Split `view` (`file` · `diff`), `against`, `style` (`null` follows `diffStyle`, whose change clears all): `window_view_split_view(split, changes)` and `window_view_open` set only fields given (to `diff` resets `against`); another file resets them.
- `window_open(opening)` → a new Window's label. `Opening`: `everything` · `project(path)` · `worktree(path)` · `folder(worktree, folder)` · `file(worktree, path)` · `projects(paths)`.
- `window_view::reach(app, Reach)` queues (one thread, errors dropped). `Reach`: `show(Opening)` fronts the Window showing exactly the target (never `everything`; a `file` also its Project), else opens one, then lands (`folder` as `landing`; `file` a kept Tab); `addProject(folder)` sets `addRequest` on the frontmost Window, else a new one; `lastUsed` fronts the **Last used Window**; `ask(action)` sets its `menuRequest`.
- `landing`, `addRequest`, `menuRequest`: once per `at`, not stored.
- Launch: `window_view::setup(app, Launch)` opens a **Window** per stored view, else `everything`; `AtLogin` none.
- Visibility is `{ projects, worktrees }`, each `all { hidden }` or `only { shown }`. `everything` → both `all`; `project` / `projects` → projects `only`; the rest both `only`.
- `window_view_hide` / `window_view_show(target)`; `window_view_adopt(project, hiddenWorktrees)` after `registry_add`. The UI never derives `shown`.
- Git panel `{ open, worktree }` (`window_view_git`): the picked Worktree, else the focused Tab's.
- Files panel `sidebar { place, pins, recents, openGroups }`, `place` `projects` · `project(path)` · `worktree(path)`: `window_view_go(place)`, `window_view_pin(worktree, pinned)`, `window_view_open_group(id, open)`.
- A Worktree gone to leads `recents` (at most 8, none pinned); landings (`reach`, an Opening, an `open` `here`) go there. A gone or hidden place becomes `projects`; gone pins, recents, Groups drop.
- `windows_get` / `WindowsChanged` list open Windows; `window_focus(label)` fronts one; `focused(app)` returns it.

Invariants:
- Stored views are the open Windows: a user close drops one unless it is the last; a quit keeps all.
- `on_run_event`: the last close never quits; `Reopen` with no Window showing → `lastUsed`.
- A shown Project has a shown Worktree: hiding its last one hides the Project.
- Hiding keeps Tabs, closing their Splits; a Project leaving the Registry deletes its Tabs.

**Files:**
- `src-tauri/src/window_view/` — `mod.rs` commands, `view.rs`, `visibility.rs`, `reach.rs`, `sidebar.rs`, `lifecycle.rs` (native Windows)
**Callers never:** build a `WebviewWindowBuilder`, list Windows in `tauri.conf.json` or set the activation policy outside `window_view/lifecycle.rs`; open a Window from the UI's Tauri API.
**Check:** `grep -rnE "WebviewWindowBuilder|set_activation_policy" src-tauri/src | grep -v 'window_view/lifecycle.rs'; grep -c '"label"\|"title"' src-tauri/tauri.conf.json`
**Status:** settled
