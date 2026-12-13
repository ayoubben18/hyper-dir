# File watcher

**Interface:**
- `app.state::<Watcher>().watch(path, Depth::Recursive | Depth::Folder, on_batch) -> CoreResult<Watch>`; `on_batch(Batch)` runs on the watcher's thread.
- `Batch { paths: Vec<PathBuf>, rescan: bool }`: absolute paths under the watched path, deduplicated over one debounce window (~100 ms). `rescan` means events were dropped; the caller re-reads everything under its path.
- Dropping the `Watch` stops it. Callers hold their `Watch` for exactly as long as they want batches.

Invariants:
- One OS watcher and one debouncer for the app, created in `watch::setup` before any feature module's `setup`; if it can't start, the app still runs and every `watch` fails as `io`.
- A batch reaches only the watches whose path contains it; overlapping watches each get their share.
- `watch` on a missing path fails as `folderMissing`; a watched path that disappears delivers its own path once, then nothing.
- Callers never block in `on_batch` on git or I/O longer than one batch; heavy work goes to a thread.

**Files:**
- `src-tauri/src/watch/` — `Watcher`, `Watch`, `Batch`, `Depth`, routing by path
`WorktreeChanged` belongs to the `worktree_watch` feature module, a caller of this seam.
**Callers never:** import `notify` or `notify_debouncer_full` outside `src-tauri/src/watch/`; start a second debouncer.
**Check:** `grep -rnE 'notify(_debouncer_full)?::' src-tauri/src | grep -v '^src-tauri/src/watch/'`
**Status:** settled
