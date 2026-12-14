# Window view

**Interface:**
- One **Window view** per **Window**: visibility, expanded folders, Tabs, Splits, Git panel, search. `window_view_get` reads the caller's; each change saves it and emits `WindowViewChanged` to that Window only. Ignored paths expanded or opened become Followed paths.
- Split `view` (`file` · `diff`), `against`, `style` (`null` follows `diffStyle`; a `diffStyle` change clears every `style`): set by `window_view_split_view`, and by `window_view_open`'s `view` (absent: `file`) and `against`; another file resets them.
- `window_open(opening)` → label of a new Window. `Opening`: `everything` · `project(path)` · `worktree(path)` · `folder(worktree, folder)` · `file(worktree, path)` · `group(paths)`.
- `window_view::reach(app, Reach) -> CoreResult<Label>` for outside callers (`hd`, Finder, `always_on`): `show(Opening)` focuses the Window showing exactly the target (never `everything`; `file` matches its Worktree or Project), else opens one, then lands (`folder` expanded, `file` a kept Tab); `lastUsed` focuses the last focused Window, or reopens every stored view.
- Launch: `window_view::setup(app, Launch)` opens a **Window** per stored view, else one `everything`; `Launch::Quiet` opens none.
- Visibility is `{ projects, worktrees }`, each `all { hidden }` or `only { shown }`. `everything` → both `all`; `project` / `group` → projects `only`; `worktree` / `folder` / `file` → both `only`. Newcomers show under `all`, stay hidden under `only`.
- `window_view_hide` / `window_view_show(target)`; `window_view_adopt(project, hiddenWorktrees)` after `registry_add`. The UI never recomputes the resolved `shown`.
- `window_view_set_search(changes)`; `views(app)` lists every view.
- Git panel `{ open, worktree }` (`window_view_git`): the picked Worktree, else the focused Tab's.
- `windows_get` / `WindowsChanged` (app-wide) list open Windows `{ label, title }`; `window_focus(label)` fronts one.

Invariants:
- Stored views and open Windows are one list: a user close drops the view unless it is the last Window; a quit keeps every view.
- Closing the last Window never quits; the Dock icon shows while a Window is open.
- A shown Project has a shown Worktree: hiding its last one hides the Project.
- Hiding keeps Tabs and closes their Splits; removing a Project from the Registry deletes its Tabs.
- The native title names its content.

**Files:**
- `src-tauri/src/window_view/` — `mod.rs` commands; `view.rs` stored views; `visibility.rs` hide, show, adopt
- `window_view/lifecycle.rs` — builds, restores and closes native Windows
**Callers never:** build a `WebviewWindowBuilder`, list Windows in `tauri.conf.json` or set the activation policy outside `window_view/lifecycle.rs`; open a Window from the UI's Tauri API.
**Check:** `grep -rnE "WebviewWindowBuilder|set_activation_policy" src-tauri/src | grep -v 'window_view/lifecycle.rs'; grep -c '"label"\|"title"' src-tauri/tauri.conf.json`
**Status:** settled; `reach`, `Launch` introducing
