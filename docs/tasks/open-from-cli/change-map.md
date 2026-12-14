# Change Map: Open from CLI

## Planned — 2026-12-13, at task creation
_Predicted from missions 1–3. Not edited afterwards; drift is measured against it._

```
Open paths (core)         [NEW]        M2
                          + AddProjectRequested
                          └ will use   Registry (register) · Window view (reach)
                          → takes paths macOS hands the app (hd, Quick Action, Open With, Dock),
                            registers them and brings the matching Window to the front or opens one
        │
Window view (core)        [extended]   M1
                          + reach · Opening::folder
                          ▲ will be called by  Open paths
                          → focuses the Window showing exactly a target or opens one, then lands on
                            a folder (expanded, scrolled into view) or a file (kept Tab)
        │
Registry (core)           [touched]    M2
                          + register
                          ▲ will be called by  Open paths
                          → registration callable from the core, returning the Registry's discovery
                            (Project, Worktree, how the path resolved) and the existing Project if registered
        │
Integrations (core)       [NEW]        M3
                          + integrations_get · integrations_install · integrations_uninstall
                          → installs and removes the `hd` link in /usr/local/bin and the Finder
                            Quick Action, and reports whether each is installed
        │
Bundled resources         [NEW]        M2 · M3
                          → the `hd` script and the "Open in hyper-dir" Quick Action ship inside the .app
        │
Shell (UI)                [touched]    M2 · M3
                          └ will use   Core bridge (AddProjectRequested, integrations commands)
                          → the add card opens prefilled on request; Settings gains "Command line and Finder"
        │
Files tree (UI)           [touched]    M1
                          → scrolls a landed folder into view

also planned: lib.rs (RunEvent::Opened) · tauri.conf.json / Info.plist (document types, resources) · bridge.rs · bindings.ts (generated) · tech-stack.md · docs/seams/git.md exception
```

## Actual — 2026-12-14, after review + doc sync (091f7a7..1cb905a)

```
Open paths (core)         [NEW]        open_paths/mod.rs
                          + opened · setup · OpenPathsState
                          ▲ called by  lib.rs run loop (RunEvent::Opened)
                          └ now uses   Registry (register) · Window view (reach)
                          → holds paths macOS hands the app until setup, registers each (a file
                            through its folder), groups bare Projects into one Window, and sends
                            every refused path to a Window's add card as Reach::AddProject
        │
Window view (core)        [extended]   reach.rs · view.rs · lifecycle.rs · mod.rs
                          + reach · Reach · Landing · AddRequest · land_on · request_add
                          ▲ called by  Open paths
                          └ now uses   Worktree files (within)
                          → reach fronts the Window showing exactly a target or opens one, then lands
                            on a folder or file; landings and add requests are stamped view state
                            (never read back from disk) instead of events, and Opening moved here
                            out of lifecycle, which shrank to open · front · frontmost
        │
Registry (core)           [touched]    mod.rs · folder.rs
                          + register · Registration
                          ▲ called by  Open paths
                          → register adds a Project or refreshes a known one's Worktrees and says
                            which Worktree the folder is in; registry_add now goes through it
        │
Integrations (core)       [NEW]        integrations/mod.rs
                          + integrations_get · integrations_install · integrations_uninstall ·
                            Integrations · IntegrationsChanged · …
                          → links /usr/local/bin/hd through one admin prompt and copies the Quick
                            Action into ~/Library/Services, never touching an hd or workflow not ours
        │
Bundled resources         [NEW]        resources/hd · resources/Open in hyper-dir.workflow
                          → the hd script (validates paths, then `open -a hyper-dir`) and the
                            Quick Action ship inside the .app
        │
Shell (UI)                [extended]   shell.tsx · settings-panel.tsx · add-project.tsx · projects-panel.tsx · shell.test.tsx
                          └ now uses   Core bridge (integrations, AddRequest)
                          → one useEachNew per stamped view field opens the Files panel on a landing
                            or the add card prefilled and inspected on an addRequest; Settings gains
                            "Command line and Finder" with Install / Uninstall per integration
        │
Core bridge (UI)          [extended]   integrations.ts · index.ts · bindings.ts (generated)
                          + integrations
                          → an integrations resource read on load and replaced on IntegrationsChanged
        │
Files tree (UI)           [touched]    files-panel.tsx
                          → Reveal is now a project or a landed folder, scrolled to and selected
                            once its row has loaded
        │
Worktree files (core)     [touched]    confine.rs · mod.rs
                          + within
                          ▲ called by  Window view
                          → confinement against a given Registry is exported, so reach's Target
                            can be resolved and tested without an app

also touched: lib.rs · bridge.rs · error.rs (notOurs, promptCancelled) · tauri.conf.json · Info.plist · CONTEXT.md · tech-stack.md · seams (index, window-view, worktree-files) · task docs
```

## Drift — planned vs actual

| Module | Planned | Actual | |
|---|---|---|---|
| Open paths (core) | `[NEW]` | `[NEW]` | as planned, minus `AddProjectRequested`: M2 stored the refusal as `WindowView.addRequest` reached through `Reach::AddProject`, since an event to a just-opened Window is lost |
| Window view (core) | `[extended]` | `[extended]` | as planned; also took the add-request half of M2 (`Reach::AddProject`, `request_add`) |
| Registry (core) | `[touched]` | `[touched]` | as planned |
| Integrations (core) | `[NEW]` | `[NEW]` | as planned |
| Bundled resources | `[NEW]` | `[NEW]` | as planned |
| Files tree (UI) | `[touched]` | `[touched]` | as planned |
| Worktree files (core) | — | `[touched]` | **unplanned** — the protect step exported `within` so reach's `Target::of` resolves against a given Registry; a testability edit, not a new dependency direction (reach already confined through it) |
| Core bridge (UI) | tail only (`bridge.rs` · `bindings.ts`) | `[extended]` | **unplanned row** — M3 added the `integrations` resource (`src/core/integrations.ts`); the plan named the bridge only as plumbing |
| Shell (UI) | `[touched]` | `[extended]` | escalated — derived from the new `shell.test.tsx` (protect step); the code itself grew more than a touch: `useEachNew` and a whole Settings section |

**Read**: the task landed where it was planned. The one design change is that the planned `AddProjectRequested` event became stamped view state (`landing`, `addRequest`), a rule worth carrying into always-on (see `review.md`). The two unplanned rows are thin: a testability export in Worktree files and the bridge resource every new core capability needs, which the next plan should draw as a row, not a tail.
