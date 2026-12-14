# Worktree files

**Interface:**
- `worktree_files::confine(app, worktree, path) -> CoreResult<Confined>`: `worktree` must be a **Worktree** of a registered **Project**; `path` is relative to it. Result: canonical, symlinks resolved; `within(&Registry, worktree, path)` does the same against a Registry the caller holds.
- Reads take a `Confined`, never a raw path: `list(&Confined) -> Folder` (entries with `kind` and `ignored`, `.git` left out), `read(&Confined) -> ReadFile { revision, content: FileContent }`, `exists(&Confined) -> bool` (a file, not a folder); `line_count(&Confined) -> Option<u32>` (`None` for binary or over ~1 MB).
- `files_exist(worktree, paths)` answers a batch: a path leaving the Worktree is `false`, not an error.
- Scanning: `listed(app, worktree) -> CoreResult<Vec<Confined>>` confines git's file list (escaping symlinks and `.git/` dropped); `open(&Confined) -> Opened` is `file { file, size }`, `tooLarge` over 10 MB, `missing` when gone, `unreadable` (not a regular file, or refused).
- `FileContent` (`content.rs`) is `text { text, lossy, plain }` · `image { mime, base64 }` · `binary { size }` · `tooLarge { size }` · `missing`. A gone file is a value, not an error.

Invariants:
- A path that escapes its Worktree (`..`, an absolute path, a symlink pointing outside, anything under `.git/`) fails as `outsideWorktree`; an unregistered Worktree fails as `notRegistered`.
- Limits live in `content.rs` (`classify(name, bytes) -> FileContent`, `limit(name)`), shared with git blobs: text up to 10 MB (`plain` above ~1 MB: shown uncoloured), images up to 20 MB, binary = a NUL byte in the first 8 KB, invalid UTF-8 decoded with `lossy: true`. `read` checks `limit` before reading.
- Ignored marks come from the Git seam (`Repository::ignored`), through `ignored(project, worktree, paths)`, which `window_view` also calls; this module never parses ignore files.
- Every read runs off the main thread and carries a fresh `revision` (Core bridge, `stale` resources).

**Files:**
- `src-tauri/src/worktree_files/` — `confine`, listing, reading, the `folder_list` / `file_read` / `files_exist` / `file_reveal` commands
- `src-tauri/src/content.rs` — classifies bytes and owns the limits; never reads a file
**Callers never:** read or list a path under a Worktree with `std::fs` outside this module; take a UI-supplied path without `confine` or `within`.
**Check:** `grep -rnE 'fs::(read|read_dir|read_to_string|File::open)|File::open' src-tauri/src | grep -vE '^src-tauri/src/(worktree_files/|themes/|store\.rs|bridge\.rs|git/|integrations/)'`
**Exceptions:** `themes/` reads the themes folder; `store.rs` reads app JSON files; `bridge.rs` reads bindings in a test; `git/` reads operation files in the git dir; `integrations/` reads `/usr/local/bin/hd` and `~/Library/Services` and copies the bundled workflow; none touches a Worktree's files.
**Status:** settled
