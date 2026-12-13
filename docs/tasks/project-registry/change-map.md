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
