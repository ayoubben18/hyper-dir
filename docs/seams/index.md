# Seams

- [Core bridge](core-bridge.md) — the UI reaches the core only through live resources, commands and events in `src/core/` · settled
- [Theme tokens](theme-tokens.md) — styles read Themes only through CSS custom properties; the core's Theme catalog is the only reader of Theme files · settled
- [Git](git.md) — the core reads repositories only through `git::Repository`, the one place that runs the `git` CLI · settled
- [File watcher](file-watcher.md) — the core watches files only through one managed `watch::Watcher`; a `Watch` handle stops on drop · settled
- [Worktree files](worktree-files.md) — the core reads a Worktree's files only through `worktree_files`, which confines every path to a registered Worktree · settled
- [Highlighter](highlighter.md) — code is coloured only through `src/reader/highlight/` (Shiki in a Web Worker), by syntax roles the Theme derives · settled
- [Git status](git-status.md) — Worktrees' git status is computed only in `git_status`, on one schedule, and reaches the UI as the `gitStatus` resource · settled
- [Window view](window-view.md) — Windows are opened, restored and closed only through `window_view`, one stored view per Window · settled
- [Search](search.md) — files are matched only in `search`, through Worktree files; results reach a Window as one patched resource · settled
- [Always on](always-on.md) — the Search hotkey, menu bar icon and Launch at login live only in `always_on`, driven by Settings · settled
- [File icons](file-icons.md) — a file's or folder's type icon comes only from `<FileIcon>` in `src/file-icons/` (Material Icon Theme SVGs) · settled
- [Read-only caret](read-only-caret.md) — a view shows a text caret only through `useCaret` in `src/reader/caret.ts`, which cancels every edit · settled
