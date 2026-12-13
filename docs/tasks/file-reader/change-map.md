# Change Map: File reader

## Planned — 2026-12-13, at task creation
_Predicted from missions 1–5. Not edited afterwards; drift is measured against it._

```
Core bridge               [extended]   M1 · M2 · M3
                          + defineResource({ read, event, stale }) · Window events (emit_to)
                          ▲ will be called by  Files tree (UI) · Reader (UI)
                          → re-reads a resource when an event signals change, and delivers a Window's
                            own state events only to that Window
        │
Worktree files (core)     [NEW]        M2 · M3 · M4
                          + confine · folder_list · file_read · files_exist · file_reveal
                          └ will use   Registry · Git seam (Repository::ignored)
                          → the one confined reader of a Worktree's folders and files, with limits,
                            ignored marks and image bytes
        │
Window view (core)        [NEW]        M2 · M3 · M4
                          + window_view_get · window_view_expand · window_view_open · window_view_keep
                            · window_view_close_tab · window_view_split · window_view_close_split
                            · window_view_focus · window_view_scrolled · WindowViewChanged
                          └ will use   Store · Worktree watch (follow) · Registry (RegistryChanged)
                          → holds and saves each Window's Tabs, Preview tab, Splits and expanded
                            folders, and tells the watcher which ignored paths the Window follows
        │
Files tree (UI)           [NEW]        M2 · M3
                          └ will use   Core bridge · Window view (core) · Worktree files (core)
                          → shows Projects → Worktrees → folders and files, virtualized, ignored
                            entries dimmed, opening files as the Preview tab
        │
Reader (UI)               [NEW]        M3 · M4 · M5
                          └ will use   Core bridge · Highlighter · Window view (core)
                          → Tabs in the titlebar, up to three Splits showing code, images and rendered
                            Markdown with links between files, and find in file
        │
Highlighter (UI)          [NEW]        M3 · M4
                          + highlight · languageOf
                          ▲ will be called by  Reader (UI)
                          → colours code by syntax role in a Web Worker, chunk by chunk
        │
Theme tokens              [extended]   M3
                          → derives the nine --syn-* syntax roles from Theme colours
        │
Shell (UI)                [touched]    M2 · M3
                          → rail avatars open the Files tree at a Project; the reading area and
                            titlebar host the Reader
        │
Registry (core)           [touched]    M1
                          − off_main
                          → runs its blocking work through the shared off-main-thread helper

also planned: blocking.rs · external.rs (external_open) · generated bindings.ts · tech-stack.md
· package.json / Cargo.toml (pinned installs) · seam docs worktree-files.md, highlighter.md
```
