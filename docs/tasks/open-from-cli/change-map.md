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
