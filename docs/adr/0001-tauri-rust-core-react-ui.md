# Tauri with a Rust core and a React UI

hyper-dir stays open all day, watches many worktrees and searches them, so idle memory and scan speed matter more than familiarity. We build on Tauri 2: the Rust core owns the file system, file watching, git and search (ripgrep's libraries, the `git` CLI); the React + TypeScript UI only renders what the core sends. Electron was rejected for its per-window memory cost, native Swift because it locks the app to macOS.

## Consequences

- No file, git or search logic in the UI; it goes through the core's commands and events.
- Search is a live scan, no on-disk index.
