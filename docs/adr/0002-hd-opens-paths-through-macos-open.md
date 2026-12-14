# `hd` opens paths through macOS `open`, not a socket

`hd <path>` in a terminal, the Finder Quick Action, Open With and a drop on the Dock icon all have to reach the running app, or launch it. We send every one of them the same way: `hd` is a shell script bundled in the `.app` that checks its paths, then runs `open -a hyper-dir <absolute paths>`; macOS hands them to the app as Tauri's `RunEvent::Opened`, at a cold launch or while it runs. A local socket or a deep-link plugin was rejected: either is a second way in to secure and keep alive for what macOS already delivers, and the Finder routes arrive as `Opened` regardless.

The terminal gets nothing back from the app. `hd` reports only what it checks itself (the path exists, sits inside a git repository); the app decides the rest and shows a refusal in a Window's add card.

`hd` is installed as a symlink at `/usr/local/bin/hd` to the bundled script, created through one macOS admin prompt (`osascript … with administrator privileges`, paths passed as argv). A symlink keeps the command matching the installed app with no copy to update; an `hd` that is not ours is never replaced.

## Consequences

- One entry point for opened paths: `open_paths`, which holds `Opened` until setup finishes, then registers and calls `window_view::reach`.
- `hd` cannot wait for the app, print its result or return a failing exit code for a path the app refuses.
- Moving or renaming the `.app` breaks the link: Settings shows `hd` as pointing elsewhere and, since it no longer points at this app, leaves it for the user to remove.
