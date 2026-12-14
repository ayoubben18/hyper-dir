# Window view

**Interface:**
- One **Window view** per **Window**. `window_view_get` reads the caller's; each change saves it and emits `WindowViewChanged` to it only. Ignored paths expanded or opened are Followed paths.
- Split `view` (`file` · `diff`), `against`, `style` (`null` follows `diffStyle`, whose change clears every `style`): set by `window_view_split_view`, and by `window_view_open`'s `view` and `against`; another file resets them.
- `window_open(opening)` → a new Window's label. `Opening`: `everything` · `project(path)` · `worktree(path)` · `folder(worktree, folder)` · `file(worktree, path)` · `group(paths)`.
- `window_view::reach(app, Reach) -> CoreResult<Label>`: `show(Opening)` fronts the Window showing exactly the target (never `everything`; a `file` also its Project), else opens one, then lands (`folder` as `landing`; `file` a kept Tab; both relative); `addProject(folder)` sets `addRequest` on the focused, else any open, else the last, else a new Window; `lastUsed` fronts the last focused Window, else reopens all.
- `landing`, `addRequest`, `menuRequest` (`request`): once per `at`, never read from disk.
- Launch: `window_view::setup(app, Launch)` opens a **Window** per stored view, else one `everything`; `Quiet` none.
- Visibility is `{ projects, worktrees }`, each `all { hidden }` or `only { shown }`. `everything` → both `all`; `project` / `group` → projects `only`; `worktree` / `folder` / `file` → both `only`. Newcomers show under `all`, not `only`.
- `window_view_hide` / `window_view_show(target)`; `window_view_adopt(project, hiddenWorktrees)` after `registry_add`. The UI never derives `shown`.
- `window_view_set_search(changes)`.
- Git panel `{ open, worktree }` (`window_view_git`): the picked Worktree, else the focused Tab's.
- `windows_get` / `WindowsChanged` (app-wide) list open Windows `{ label, title }`; `window_focus(label)` fronts one.

Invariants:
- Stored views are the open Windows: a user close drops the view unless it is the last Window; a quit keeps every view.
- Closing the last Window never quits; the Dock icon shows while a Window is open.
- A shown Project has a shown Worktree: hiding its last one hides the Project.
- Hiding keeps Tabs and closes their Splits; removing a Project from the Registry deletes its Tabs.
- The native title names its content.

**Files:**
- `src-tauri/src/window_view/` — `mod.rs` commands; `view.rs` stored views; `visibility.rs` hide, show, adopt; `reach.rs` `reach`
- `window_view/lifecycle.rs` — builds, restores and closes native Windows
**Callers never:** build a `WebviewWindowBuilder`, list Windows in `tauri.conf.json` or set the activation policy outside `window_view/lifecycle.rs`; open a Window from the UI's Tauri API.
**Check:** `grep -rnE "WebviewWindowBuilder|set_activation_policy" src-tauri/src | grep -v 'window_view/lifecycle.rs'; grep -c '"label"\|"title"' src-tauri/tauri.conf.json`
**Status:** settled; `lastUsed`, `Launch` introducing
