# Post-Implementation Review: Project registry
**Reviewed**: 2026-12-13   **Scope**: missions 1–3 + protect / commits `c4ef5ca..b881b62`

## Applied — safe fixes ✅ (commit c086d89)
- [slop-defender, reusability-inspector] the add card's errors used a new `.err` class beside the app's `.error`; now `.error` (rule `.addc .error` keeps the colour over `.addc p`) — src/shell/add-project.tsx, src/shell/projects.css

## Open — need your judgment ⬜
### ✅ [cleaner-architecture] the Git seam discards what `discover` learned, so the Registry runs git twice
- **Files**: src-tauri/src/git/mod.rs:26-51, src-tauri/src/registry/folder.rs:51-79
- **Why it matters**: `Repository::discover` runs `git worktree list`, keeps only the Main worktree, then callers call `worktrees()`, which runs it again. Every inspect, add and per-Project refresh spawns git twice. Telling a linked worktree from a subfolder (canonicalize + compare with `main_worktree()`) is git knowledge living in `registry/folder.rs`, outside the seam.
- **Suggested change**: let `Repository::discover` keep the parsed Worktrees and report how it resolved (Main / linked worktree / subfolder); `folder::discover` then only maps it into a `Candidate`. A seam interface change: update `docs/seams/git.md`.
- **Resolved** in 75a7bf4: `Repository::locate(path) -> Located { repository, worktrees, folder, worktree, place: Place }`; `registry/folder.rs` only maps it.

### ✅ [cleaner-architecture] sidebar navigation is three separately updated states in `Shell`
- **Files**: src/shell/shell.tsx:14-20,43-62, src/shell/panels.tsx:6-30
- **Why it matters**: `mode`, `adding` and `reveal` are one fact (what the sidebar shows and where it points), passed through `Sidebar` and reset by hand in `onMode` / `showAdding`. The next cross-panel jump (file-reader pointing at the tree) adds another prop and another reset to remember.
- **Suggested change**: one navigation value, e.g. `{ mode: "projects", adding?, reveal? } | { mode: "files" } | …`, set by intent functions (`openProjects({ adding })`, `revealProject(path)`).
- **Resolved** in 3a9b763: `useNavigation()` in src/shell/navigation.ts holds one `Navigation`; intents `toggle`, `show`, `hide`, `addProject`, `closeAddCard`, `revealInFiles`, `revealProject` (tested).

### ✅ [reusability-inspector] "already registered" wording lives in Rust and TS
- **Files**: src/shell/add-project.tsx:22, src-tauri/src/registry/project.rs (~75)
- **Why it matters**: inspect shows the TS copy, add shows the Rust copy; they already differ by a full stop, and a wording change must be made twice.
- **Suggested change**: have `registry_inspect` fail with the same `alreadyRegistered` `CoreError` through one `Registry` helper; drop `Candidate.alreadyRegistered`. Changes the `Candidate` interface and bindings.
- **Resolved** in e2306b0: `Registry::ensure_new` is the one refusal, used by `add` and `registry_inspect`; `Candidate.alreadyRegistered` and the TS copy are gone.

### ✅ [reusability-inspector] `.confirm div` repeats `.row`
- **Files**: src/shell/projects.css:176-180 (vs :109-113)
- **Why it matters**: two rules for one button-row look; a spacing change misses one.
- **Suggested change**: give the confirm's button group `className="row"` and delete `.confirm div`. Styling, not test-covered, so left open.
- **Resolved** in 3a9b763.

## Clean lenses
- slop-defender: no further findings (comments, wrappers, `Persisted`, tests checked).

## Checked, dropped
- [all] `registry::refresh` applies the result twice — deliberate: the second apply merges onto what `Store` holds at save time, so concurrent adds and removes survive.
- [cleaner-architecture, reusability-inspector] save-then-emit in Registry mirrors `settings_update`; folding the emit into `Store` would tie it to Tauri.
- [slop-defender] `registry_get` returning `CoreResult` though it cannot fail — matches `settings_get` / `themes_get`.
- [reusability-inspector] temp-folder helpers in three test modules — test-only, not worth a shared module yet.
- [slop-defender] `folderMissing` as the kind for a relative typed path — debatable naming, not slop.

## Architecture sync
No open findings. Applied in place: tech-stack Entry Points gain the six `registry_*` commands and `RegistryChanged`; Stack gains `tauri-plugin-dialog` =2.9.0 (Rust only); Constraints cover `registry.json` through `store::Store` and the `git` CLI requirement; the Core testing exemplar moves to `src-tauri/src/store.rs` plus the git temp-repo tests. Git seam gains the blocking-call invariant and moves to `settled` (code landed, Check empty, its one caller goes through it); theme-tokens lists `--p1`…`--p6`.

## PR review
PR #2, 2026-12-13. Seams: 1 applied ✅. Rules: 1 applied ✅. Security: clean.

- ✅ seams — `docs/seams/git.md` now states that `Worktree` / `Head` are a persisted format (`registry.json`) and sent to the UI: new fields take a serde default, never rename one. A Registry-owned stored type would be the heavier alternative if the format needs to diverge from git's.
- ✅ rules — add card said "checkouts" (a CONTEXT.md _Avoid_ term); now "worktrees".
