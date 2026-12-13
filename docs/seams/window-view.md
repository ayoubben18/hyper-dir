# Window view

**Interface:**
- `window_view::open(app, Opening) -> CoreResult<Label>`: makes a **Window view** and its native **Window** together. `Opening` is `everything` · `project(path)` · `worktree(path)` · `folder(worktree, folder)` · `file(target)` · `group(paths)`; command `window_open(opening)`. Always a new Window.
- `window_view::reach(app, Reach) -> CoreResult<Label>`, `Reach` = `show(Opening)` · `lastUsed`: `show` focuses the Window showing exactly the target, or calls `open`; then lands (`folder` expanded and scrolled to, `file` a kept Tab).
- A `reach` match shows only that Project (`project`), only that Worktree (`worktree`, `folder`), only those Projects (`group`), or the file's Worktree or Project (`file`); an `everything` view never matches.
- `lastUsed` focuses the last focused Window, or reopens every stored view; never in `open`. Callers outside the UI (`hd`, Finder, `always_on`) use `reach`.
- Launch: `window_view::setup(app, Launch)` opens one **Window** per stored view, or one `everything` Window when none is stored; `Launch::Quiet` (a login launch) opens none.
- A view's visibility is `{ projects, worktrees }`, each `all { hidden }` or `only { shown }`. `everything` → both `all`; `project` / `group` → projects `only`, worktrees `all`; `worktree` / `folder` / `file` → both `only`. Newcomers show under `all`, stay hidden under `only`.
- The view payload carries the resolved `shown` Projects and Worktrees; the UI never recomputes visibility.
- The view also holds its search state (query, toggles, **Search scope**, collapsed groups), written by `window_view_set_search(state)`; the Search seam reacts to `WindowViewChanged`.
- `WindowsChanged` (app-wide) lists open Windows `{ label, title }`; `window_focus(label)` fronts one.

Invariants:
- Stored views and open Windows are one list: a user close (`CloseRequested`) drops the view unless it is the last Window; a quit keeps every view.
- Closing the last Window never quits; only an explicit quit does. The Dock icon shows exactly while a Window is open.
- A Project shown in a view always has at least one shown Worktree: hiding the last one hides the Project.
- Hiding never deletes Tabs; it closes the Splits showing them. Removing a Project from the Registry deletes its Tabs.
- The native title names what it shows.

**Files:**
- `src-tauri/src/window_view/` — the Store, visibility, commands; `lifecycle.rs` creates, restores and closes native Windows
**Callers never:** build a `WebviewWindowBuilder`, list Windows in `tauri.conf.json` or set the activation policy outside `window_view/lifecycle.rs`; open a Window from the UI's Tauri API.
**Check:** `grep -rnE "WebviewWindowBuilder|set_activation_policy" src-tauri/src | grep -v 'window_view/lifecycle.rs'; grep -c '"label"\|"title"' src-tauri/tauri.conf.json`
**Status:** introducing
