# Window view

**Interface:**
- One **Window view** per **Window**. `window_view_get` reads the caller's; each change saves it, emits `WindowViewChanged` to it only, and re-derives Followed paths (ignored paths expanded or opened).
- Split `view` (`file` · `diff`), `against`, `style` (`null` follows `diffStyle`, whose change clears every `style`): `window_view_split_view(split, changes)` sets only the fields given (to `diff` resets `against`); so does `window_view_open`; another file resets them. `MOST_SPLITS` (bindings).
- `window_open(opening)` → a new Window's label. `Opening`: `everything` · `project(path)` · `worktree(path)` · `folder(worktree, folder)` · `file(worktree, path)` · `projects(paths)`.
- `window_view::reach(app, Reach)` queues; one thread runs it, errors dropped.
- `Reach`: `show(Opening)` fronts the Window showing exactly the target (never `everything`; a `file` also its Project), else opens one, then lands (`folder` as `landing`; `file` a kept Tab); `addProject(folder)` sets `addRequest` on the focused, else any open, else the last, else a new Window; `lastUsed` fronts the last focused Window, else reopens all; `ask(action)` sets its `menuRequest`.
- `landing`, `addRequest`, `menuRequest`: once per `at`, never read from disk.
- Launch: `window_view::setup(app, Launch)` opens a **Window** per stored view, else one `everything`; `AtLogin` none.
- Visibility is `{ projects, worktrees }`, each `all { hidden }` or `only { shown }`. `everything` → both `all`; `project` / `projects` → projects `only`; `worktree` / `folder` / `file` → both `only`.
- `window_view_hide` / `window_view_show(target)`; `window_view_adopt(project, hiddenWorktrees)` after `registry_add`. The UI never derives `shown`.
- Git panel `{ open, worktree }` (`window_view_git`): the picked Worktree, else the focused Tab's.
- `windows_get` / `WindowsChanged` list open Windows `{ label, title }`; `window_focus(label)` fronts one; `focused(app)` returns the focused one.

Invariants:
- Stored views are the open Windows: a user close drops the view unless it is the last Window; a quit keeps every view.
- `on_run_event`: the last close never quits; `Reopen` with no Window showing → `lastUsed`. The Dock icon shows while a Window is open.
- A shown Project has a shown Worktree: hiding its last one hides the Project.
- Hiding keeps Tabs and closes their Splits; removing a Project from the Registry deletes its Tabs.

**Files:**
- `src-tauri/src/window_view/` — `mod.rs` commands; `view.rs` views; `visibility.rs`; `reach.rs`; `lifecycle.rs` native Windows
**Callers never:** build a `WebviewWindowBuilder`, list Windows in `tauri.conf.json` or set the activation policy outside `window_view/lifecycle.rs`; open a Window from the UI's Tauri API.
**Check:** `grep -rnE "WebviewWindowBuilder|set_activation_policy" src-tauri/src | grep -v 'window_view/lifecycle.rs'; grep -c '"label"\|"title"' src-tauri/tauri.conf.json`
**Status:** settled
