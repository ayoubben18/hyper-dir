<p align="center">
  <img src="src-tauri/icons/128x128@2x.png" width="128" height="128" alt="hyper-dir logo">
</p>

<h1 align="center">hyper-dir</h1>

<p align="center">
  An always-open macOS app for reading many codebases at once.
</p>

hyper-dir shows every project you register side by side: its files, its git worktrees, what changed and its git status, with search across all of them. It is a reader. It never edits your code or writes to git.

## Features

- **Many projects, one window.** Register folders once; each project lists its worktrees with their branch and change count.
- **Tabs and splits.** Open files in tabs and read up to three side by side.
- **Changes.** Read any changed file as a diff, unified or side by side, with changed words marked.
- **Search everywhere.** Search file contents or jump to a file by name across every project, from inside the app or from a global hotkey.
- **Markdown.** Rendered with GitHub's flavour, Mermaid diagrams included.
- **Themes.** Built-in light and dark themes (Slate, Tokyo Night, Catppuccin, Gruvbox, Nord, Rosé Pine, Dracula, Solarized), plus your own as JSON files.
- **Always on.** Runs from the menu bar, can launch at login, and restores every window on relaunch.

## Keyboard shortcuts

| Keys | Action |
| --- | --- |
| ⌘P | Go to file |
| ⌘⇧F / ⌘⌥F | Search all projects / this project |
| ⌃⌥Space | Search from anywhere (configurable) |
| ⌘W | Close tab |
| ⌥⌘W / ⌥⇧⌘W | Close other tabs / all tabs |
| ⌃Tab / ⌃⇧Tab | Next / previous tab |
| ⌘\\ | Split |
| ⌘1 – ⌘3 | Focus a split |
| ⌘F | Find in file |
| ⌘= / ⌘− / ⌘0 | Zoom in / out / actual size |
| ⌘N | New window |
| ⌘, | Settings |

Right-click a tab for Close, Close Other Tabs, Close Tabs to the Right and Close All Tabs; middle-click closes it.

## Your own themes

Drop a JSON file into `~/Library/Application Support/dev.hyperdir.app/themes/` and pick it in Settings. It reloads as you save. Copy a built-in from [`src-tauri/src/themes/builtin/`](src-tauri/src/themes/builtin/) to start; only `kind` (`light` or `dark`) is required, and any missing key falls back to the built-in theme of that kind. `fonts` takes any installed family, or `system-ui` / `ui-monospace` for the Mac's own SF fonts.

## Build from source

Needs macOS, [Rust](https://rustup.rs), Node.js and [pnpm](https://pnpm.io).

```sh
pnpm install
pnpm tauri dev        # run in development
pnpm app:install      # build a release and copy it to /Applications
```

Checks:

```sh
pnpm test                                              # UI tests (Vitest)
cargo test --manifest-path src-tauri/Cargo.toml       # core tests
pnpm typecheck && pnpm lint
```

## How it is built

A Rust core ([Tauri 2](https://tauri.app)) in `src-tauri/` reads files, git and search, and a React UI in `src/` draws them. The UI talks to the core only through generated, typed bindings. [`CONTEXT.md`](CONTEXT.md) defines the domain words, and [`docs/`](docs/) holds the architecture, the seams between modules and the decision records.
