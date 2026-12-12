# Change Map: App foundation

## Planned — 2026-12-12, at task creation
_Predicted from missions 1–2. Not edited afterwards; drift is measured against it._

```
Core bridge (UI)          [NEW]        M1
                          + defineResource · useResource · useCommand · useCoreEvent · CoreProvider · …
                          + tauriCore · fakeCore
                          ▲ will be called by  Rail window shell · Theme tokens
                          → the only door from the UI to the core: live resources, commands and events
                            typed from Rust, with a fake core for tests
        │
Core bridge (core)        [NEW]        M1
                          + CoreError · CoreResult
                          ▲ will be called by  Settings (core)
                          → registers every command and event in one tauri-specta builder and keeps
                            the generated bindings fresh
        │
Settings (core)           [NEW]        M1
                          + settings_get · settings_update · SettingsChanged · Settings
                          └ will use   Core bridge (core)
                          → owns settings.json: defaults, atomic save, bad-file recovery, broadcasts
                            each change to every Window and sets the native window appearance
        │
Theme tokens              [NEW]        M2
                          + applyAppearance
                          └ will use   Core bridge (UI)
                          → turns Settings into light/dark Theme, density and text size the whole UI reads
        │
Rail window shell         [NEW]        M2
                          └ will use   Core bridge (UI) · Theme tokens
                          → the prototype's window: overlay titlebar, full rail, sidebar panels with a
                            real Settings panel, reading area, Git panel, menu and shortcuts
        │
App runtime               [NEW]        M1 · M2
                          → builds and installs hyper-dir.app, registers plugins (window frame restore)
                            and the native menu

also planned: package and tooling config (pnpm, Biome, Vitest, Cargo, tauri.conf) · generated bindings.ts · fonts
```
