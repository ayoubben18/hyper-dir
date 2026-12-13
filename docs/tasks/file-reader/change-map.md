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

## Actual — 2026-12-13, after review + doc sync (779964e..3f49523)

```
Window view (core)        [NEW]        window_view/mod.rs · window_view/view.rs
                          + window_view_{get, open, keep, close_tab, split, …} · WindowViewChanged
                          ▲ called by  Files tree (UI) · Reader (UI)   (through Core bridge `windowView`)
                          └ now uses   Store · Registry (RegistryChanged) · Worktree files (confine)
                                       · Git (Repository::ignored) · Worktree watch (follow)
                          → keeps each Window's own expanded Projects and folders, Tabs with one
                            Preview tab, and up to three Splits (scroll line, code or rendered mode)
                            in window-views.json, emitted only to that Window; ignored expanded
                            folders and open files become its Followed paths, and Projects that
                            leave the Registry leave every view
        │
Worktree files (core)     [NEW]        mod.rs · confine.rs · file.rs · folder.rs
                          + confine · folder_list · file_read · files_exist · file_reveal · Confined · …
                          ▲ called by  Window view (core) · Core bridge (folder · file · filesExist)
                          └ now uses   Registry (owner_of) · Git (Repository::ignored) · blocking · revision
                          → the one reader of a Worktree's disk: confines every UI path to a
                            registered Worktree (refusing `..`, absolute paths, outward symlinks and
                            `.git`), lists folders with ignored marks, reads a file as text, image,
                            binary, too large or missing under size limits, answers batch existence
                            for Markdown links, and reveals a file in Finder
        │
Core bridge               [extended]   resource.ts · tauri-core.ts · worktree-files.ts · window-view.ts
                                       · bridge.rs · error.rs
                          + file · folder · filesExist · windowView · useResources · CoreError::at_folder
                          ▲ called by  Files tree (UI) · Reader (UI) · Git (at_folder)
                          → a resource can now be re-read when its event says it is `stale` (one
                            read in flight, one queued), many args can be held at once, the UI
                            listens through its own Window so Window-only events stay private, and
                            errors gain outsideWorktree, notRegistered and unsupportedLink plus one
                            shared "not found → folderMissing" mapping
        │
Files tree (UI)           [NEW]        files-panel.tsx · rows.ts · files.css
                          + FilesPanel · Reveal
                          └ now uses   Core bridge · Reader (VirtualRows) · Shell (avatar · icons · headName)
                          → shows Projects → Worktrees → folders and files as one virtualized flat
                            list built from the Window view's expanded set, dims ignored entries,
                            marks Missing projects, and opens a clicked file as the Preview tab
        │
Reader (UI)               [NEW]        reader.tsx · split.tsx · tabs.tsx · file-view.tsx · code-view.tsx
                                       · markdown/ · find/ · virtual-rows.tsx
                          + Reader · Tabs · FindBar · MarkdownView · VirtualRows · findInLines · …
                          ▲ called by  Shell (UI) · Files tree (UI)
                          └ now uses   Core bridge · Highlighter · Window view (core)
                                       · Worktree files (file · filesExist · fileReveal) · externalOpen
                          → puts Tabs in the titlebar and up to three Splits in the reading area,
                            showing virtualized coloured code, images, notes for binary, too-large
                            or missing files, and Markdown rendered with GFM and sanitized HTML whose
                            links open Worktree files beside or leave through external_open; ⌘F
                            finds over code lines or over the rendered Markdown text
        │
Highlighter (UI)          [NEW]        highlight/index.ts · worker.ts · roles.ts · languages.ts
                          + highlight · languageOf · languageOfFence · Highlighting · Token · Role
                          ▲ called by  Reader (UI)   (code view and Markdown fences)
                          → colours code with Shiki in a module Web Worker, chunk by chunk, into
                            Tokens tagged with nine syntax roles, so the Theme picks the colours;
                            each grammar loads as its own chunk
        │
Theme tokens              [touched]    tokens.css
                          + --syn-* (9 roles) · --mark-bg · --found-bg · --found-current-bg
                          → derives the nine syntax-role colours from each Theme, plus the
                            landed-line mark and Find's match and current-match backgrounds
        │
Shell (UI)                [rewritten]  shell.tsx · panels.tsx · projects-panel.tsx · shell.css · icons.tsx
                          + headName
                          − Reveal   (moved to Files tree)
                          └ now uses   Files tree (UI) · Reader (UI)
                          → mounts the Files tree in the Files panel and the Reader and its Tabs in
                            the reading area and titlebar; a rail avatar now opens Files at its
                            Project. The deletions are moves: Reveal and the placeholder `.reader`
                            styles went to their new owners
        │
Registry (core)           [reduced]    registry/mod.rs · registry/project.rs
                          + Registry::owner_of
                          − off_main
                          ▲ called by  Worktree files (core) · Window view (core)
                          → runs blocking work through the shared blocking::off_main, and answers
                            which Project owns a Worktree, the lookup confine is built on
        │
Git (core)                [reduced]    git/mod.rs
                          ▲ called by  Worktree files (core) · Window view (core)   (Repository::ignored)
                          └ now uses   Core bridge (CoreError::at_folder)
                          → canonical_folder maps "not found" through the shared CoreError::at_folder
                            instead of its own copy; Repository::ignored gains its first callers

also touched: Worktree watch (follow goes live, dead_code expect dropped) · menu.rs (Close Window
→ ⌘⇧W) · external.rs (external_open) · blocking.rs · revision.rs · lib.rs · vite.config.ts (ES
workers) · package.json · Cargo.toml · tech-stack.md · 4 seam docs · generated bindings.ts
· pnpm-lock.yaml · Cargo.lock
```

## Drift — planned vs actual

| Module | Planned | Actual | |
|---|---|---|---|
| Window view (core) | `[NEW]` | `[NEW]` | as planned; also gained `window_view_expand_project` (M2) and `window_view_set_mode` (M4), which the plan did not name |
| Worktree files (core) | `[NEW]` | `[NEW]` | as planned |
| Core bridge | `[extended]` | `[extended]` | as planned; `CoreError::at_folder` added by the post-review fix |
| Files tree (UI) | `[NEW]` | `[NEW]` | as planned |
| Reader (UI) | `[NEW]` | `[NEW]` | as planned; Markdown view and Find live inside it as `markdown/` and `find/` |
| Highlighter (UI) | `[NEW]` | `[NEW]` | as planned; `languageOfFence` added for Markdown fences (M4) |
| Registry (core) | `[touched]` | `[reduced]` | as planned in direction (`− off_main`); `+ owner_of` was not predicted — M2's `confine` needs the owning Project |
| Git (core) | — (named only as "will use") | `[reduced]` | **unplanned** — the post-review fix (2569b45) folded `canonical_folder`'s not-found mapping into `CoreError::at_folder` |
| menu.rs | — | tail | **unplanned** — M3 moved Close Window to ⌘⇧W so ⌘W closes a Tab |
| revision.rs | — | tail | **unplanned** — M1 added `revision::next()` so `stale` reads carry a core-wide revision |
| vite.config.ts | — | tail | **unplanned** — M3 switched workers to ES format so grammars split into chunks |
| Window view → Worktree files | — | (seam) | **unplanned seam** — Window view confines expand and open paths through `worktree_files::confine` (M2, M3) |
| Files tree → Reader | — | (seam) | **unplanned seam** — the Files tree renders through `VirtualRows`, which lives in `src/reader/` (M2) |
| Files tree → Shell | — | (seam) | **unplanned seam** — the Files tree borrows the Shell's avatar, icons and `headName` (M2) |
| Shell (UI) | `[touched]` | `[rewritten]` | escalated — mechanically only: `Reveal` and the `.reader` styles moved out, which reads as deletions |
| Theme tokens | `[extended]` | `[touched]` | lighter — no new file; the roles went into `tokens.css`, which also gained Find and mark backgrounds |

Predicted, untouched: none. Every planned module and every "also planned" file was reached.

**Read**: the task landed where it was planned. Its unplanned reach is small and explained: one
post-review refactor into Git, a keyboard change in the menu, and a revision counter the `stale`
resources needed. The seams are the more interesting drift. The Files tree now depends on the
Reader (`VirtualRows`) and on Shell internals (`headName`, avatar), so `VirtualRows` and those helpers
are shared UI that no module owns; worth the next task's deepening scan. Window view calling
`confine` directly is sound (it is the Worktree files seam) but was not drawn.
