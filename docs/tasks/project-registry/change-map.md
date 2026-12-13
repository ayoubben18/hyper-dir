# Change Map: Project registry

## Planned — 2026-12-12, at task creation
_Predicted from missions 1–3. Not edited afterwards; drift is measured against it._

```
Registry (core)           [NEW]        M3
                          + registry_get · registry_inspect · registry_add · registry_remove · registry_refresh · …
                          + registry_pick_folder · RegistryChanged · Registry · Project
                          └ will use   Git · Store · Core bridge (core)
                          → owns registry.json: registers a Project from any folder, refreshes its
                            Worktrees on launch and on demand, marks Missing projects, removes on
                            request, and tells every Window
        │
Git                       [NEW]        M2
                          + Repository::discover · worktrees · Worktree · Head
                          ▲ will be called by  Registry (core)
                          → the one place that runs the git CLI, read-only and non-interactive,
                            answering with typed Worktrees and typed errors
        │
Store                     [NEW]        M1
                          ▲ will be called by  Settings (core) · Registry (core)
                          → loads and atomically saves a typed JSON file, with defaults, a revision
                            and bad-file recovery, for any feature module
        │
Settings (core)           [reduced]    M1
                          └ will use   Store
                          → keeps its behaviour but hands file handling to Store
        │
Core bridge (UI)          [extended]   M3
                          ▲ will be called by  Rail window shell
                          → gains the registry resource and its fakeCore seed
        │
Rail window shell         [extended]   M3
                          └ will use   Core bridge (UI) · Theme tokens
                          → a real Projects panel (add card, Refresh, Remove, Missing badge), Project
                            avatars in the rail, and Add project in the Files panel
        │
Theme tokens              [touched]    M3
                          → gains the six Project identity colours

also planned: Core bridge (core) registration in bridge.rs · generated bindings.ts · tauri-plugin-dialog in Cargo.toml and capabilities
```

## Planned (revision 1) — 2026-12-13, mission 3 re-scoped
_Reconcile fix from `/reconcile-roadmap mac-daily-driver`: app-foundation M2 now owns `--p1`…`--p5` as Theme colours. Replaces only the Theme tokens row above; the rest stands._

```
Theme tokens              [touched]    M3
                          → tokens.css gains only the derived --p6 (color-mix of --p2 and --p4);
                            --p1…--p5 are read from the Theme stylesheet
        │
Rail window shell         [extended]   M3
                          └ will use   Theme tokens
                          → maps a Project's colour slot (1–6) to var(--pN); never a hex value
```

## Actual — 2026-12-13, after review + doc sync (c4ef5ca..7da4f37)

```
Registry (core)           [NEW]        registry/mod.rs · project.rs · folder.rs
                          + registry_get · registry_add · registry_remove · registry_inspect · registry_refresh · …
                          + registry_pick_folder · RegistryChanged · Registry · Project · Candidate
                          └ now uses   Git · Store · Core bridge (core) · tauri-plugin-dialog
                          → owns registry.json: inspects and registers a Project from any folder,
                            names and colours it, refreshes every Project's Worktrees off the main
                            thread on launch and on Refresh, marks Missing projects, and tells every Window
        │
Git                       [NEW]        git/mod.rs · run.rs · worktree.rs
                          + Repository::discover · main_worktree · worktrees · Worktree · Head
                          ▲ called by  Registry (core)
                          → the one place that spawns git: read-only env, 20 s timeout, typed
                            Worktrees and typed refusals (gitMissing, bareRepository, …)
        │
Store                     [NEW]        store.rs
                          + Store::open · current · update · Persisted
                          ▲ called by  Settings (core) · Registry (core)
                          → holds one persisted JSON value in memory and saves it atomically under
                            one lock, bumping its revision; unreadable files are kept as .bad
        │
Settings (core)           [rewritten]  settings/mod.rs · settings/store.rs (deleted)
                          − Settings::with · settings::store
                          └ now uses   Store
                          → same behaviour; file handling, the lock and the revision moved to Store
        │
Core bridge (core)        [touched]    bridge.rs · error.rs · lib.rs
                          + CoreError::new · alreadyRegistered · gitMissing · notARepository · …
                          → registers the Registry module and carries six new error kinds
        │
Core bridge (UI)          [extended]   core/registry.ts · index.ts · bindings.ts (generated)
                          + registry
                          ▲ called by  Rail window shell
                          → gains the registry resource; fakeCore needed no change
        │
Rail window shell         [extended]   projects-panel.tsx · add-project.tsx · avatar.tsx · worktree-row.tsx · projects.css · …
                          + ProjectsPanel · AddProject · ProjectAvatar · WorktreeRow · plural
                          └ now uses   Core bridge (UI) · Theme tokens
                          → a real Projects panel (two-step add card, Refresh, inline Remove,
                            Missing badge), rail avatars that reveal their card, Add project in Files
        │
Theme tokens              [touched]    tokens.css
                          → gains --p6 (color-mix of --p2 and --p4) and --radius-l for the cards

also touched: Cargo.toml · Cargo.lock (generated) · tech-stack.md · seams git / index / theme-tokens · task docs
```

## Drift — planned vs actual

| Module | Planned | Actual | |
|---|---|---|---|
| Registry (core) | `[NEW]` | `[NEW]` | as planned; adds `Candidate` (implied by `registry_inspect`'s "candidate") |
| Git | `[NEW]` | `[NEW]` | as planned |
| Store | `[NEW]` | `[NEW]` | as planned |
| Settings (core) | `[reduced]` | `[rewritten]` | **escalated** — M1 moved the in-memory copy, its lock and the revision bump into Store too, not only file handling |
| Core bridge (core) | tail (bridge.rs) | `[touched]` | **unplanned in error.rs** — M2/M3 added six `CoreErrorKind`s and `CoreError::new`; the plan listed the refusals but not where their kinds live |
| Core bridge (UI) | `[extended]` | `[extended]` | as planned |
| Rail window shell | `[extended]` | `[extended]` | as planned |
| Theme tokens | `[touched]` (rev. 1: only `--p6`) | `[touched]` | **wider** — M3 also re-added `--radius-l` (removed as unused in app-foundation's review), now read by the card styles |
| capabilities | tail | — | **predicted, untouched** — the picker is called from Rust, so no capability permission was needed (recorded in M3's summary) |

**Read**: the task landed where it was planned. The only unplanned reach is `error.rs`, which every refusal-carrying feature will touch — expected, not a locality problem. The Settings escalation is a deeper Store than planned, which is the good direction.
