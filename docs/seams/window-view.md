# Window view

**Interface:**
- `window_view::open(app, Opening) -> CoreResult<Label>`: makes a **Window view** and its native **Window** in one step. `Opening` is `everything` · `project(path)` · `worktree(path)` · `folder(worktree, folder)` · `file(target)` · `group(paths)`; command `window_open(opening)`. Always a new Window.
- `window_view::reach(app, Opening) -> CoreResult<Label>`: focuses the Window that shows exactly the target, or calls `open`; then lands: `folder` expanded and scrolled into view, `file` open as a kept Tab.
- A `reach` match shows only that Project (`project`), only that Worktree (`worktree`, `folder`), only those Projects (`group`), or the file's Worktree or Project (`file`); an `everything` view never matches. Callers outside the UI (the `hd` command, Finder, a global hotkey) use `reach`.
- Launch: `window_view::setup` opens one **Window** per stored view, or one `everything` Window when none is stored.
- A view's visibility is `{ projects, worktrees }`, each `all { hidden }` or `only { shown }`. `everything` → both `all`; `project` / `group` → projects `only`, worktrees `all`; `worktree` / `folder` / `file` → both `only`. Newcomers follow from that: they show under `all` and stay hidden under `only`.
- The view payload carries the resolved `shown` Projects and Worktrees; the UI filters through it and never recomputes visibility.
- The view also holds its search state (query, toggles, **Search scope**, collapsed groups), written by `window_view_set_search(state)`; the Search seam reacts to `WindowViewChanged`.
- `WindowsChanged` (app-wide) lists open Windows `{ label, title }`; `window_focus(label)` brings one to the front.

Invariants:
- Stored views and open Windows are one list: a user close (`CloseRequested`) drops the view unless it is the last Window; a quit keeps every view.
- A Project shown in a view always has at least one shown Worktree: hiding the last one hides the Project.
- Hiding never deletes Tabs; it closes the Splits showing them. Removing a Project from the Registry deletes its Tabs.
- The native title names what the Window shows.

**Files:**
- `src-tauri/src/window_view/` — the Store, visibility, commands; `lifecycle.rs` creates, restores and closes native Windows
**Callers never:** build a `WebviewWindowBuilder` or list Windows in `tauri.conf.json` outside `window_view/lifecycle.rs`; open a Window from the UI's Tauri API.
**Check:** `grep -rn "WebviewWindowBuilder" src-tauri/src | grep -v 'window_view/lifecycle.rs'; grep -c '"label"\|"title"' src-tauri/tauri.conf.json`
**Status:** introducing
