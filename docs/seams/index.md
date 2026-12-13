# Seams

- [Core bridge](core-bridge.md) — the UI reaches the core only through live resources, commands and events in `src/core/` · settled
- [Theme tokens](theme-tokens.md) — styles read Themes only through CSS custom properties; the core's Theme catalog is the only reader of Theme files · settled
- [Git](git.md) — the core reads repositories only through `git::Repository`, the one place that runs the `git` CLI · settled
- [File watcher](file-watcher.md) — the core watches files only through one managed `watch::Watcher`; a `Watch` handle stops on drop · introducing
