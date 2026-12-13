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

## Planned (extension 1) — 2026-12-13, built-in Themes moved in from custom-themes
_Mission 2 now also builds the Theme catalog. The original `## Planned` above stays untouched._

```
Theme catalog (core)      [NEW]        M2
                          + themes_get · ThemesChanged · Theme · ThemeColors · ThemeFonts
                          └ will use   Core bridge (core) · Settings (core)
                          → the built-in light and dark Themes as data, resolved for the light and dark
                            Theme chosen in Settings
        │
Settings (core)           [CHANGED]    M2
                          + lightTheme · darkTheme
        │
Theme tokens              [CHANGED]    M2
                          + applyTheme
                          └ will use   Core bridge (UI) · Theme catalog (core)
                          → writes the one Theme stylesheet; tokens.css keeps scales and derived values
```

## Actual — 2026-12-13, after review + doc sync (f17d0ca..1ed1869)

```
Core bridge (UI)          [NEW]        src/core/resource.ts · hooks.ts · tauri-core.ts · fake-core.ts
                          + useResource · useCommand · useCoreEvent · defineResource · tauriCore · …
                          + CoreProvider · fakeCore · settings · themes · ResourceState · …
                          ▲ called by  Rail window shell · Theme tokens
                          → the only door from the UI to the core: shared revisioned resources with one
                            listener per Window, commands and events that never throw, a fake for tests
        │
Core bridge (core)        [NEW]        src-tauri/src/bridge.rs · error.rs
                          + builder · export · CoreError · CoreErrorKind · CoreResult
                          ▲ called by  Settings (core) · Theme catalog (core) · App runtime
                          → one tauri-specta builder for every command and event; a test fails while the
                            committed bindings.ts is stale
        │
Settings (core)           [NEW]        src-tauri/src/settings/mod.rs · store.rs
                          + settings_get · settings_update · setup · Settings · SettingsChanges · …
                          └ now uses   Core bridge (core)
                          → owns settings.json (atomic save, .bad recovery, partial updates bumping the
                            revision), broadcasts SettingsChanged and sets the native appearance
        │
Theme catalog (core)      [NEW]        src-tauri/src/themes/mod.rs · catalog.rs · builtin/*.json
                          + themes_get · setup · Catalog · Theme · ThemeColors · ThemeFonts · …
                          └ now uses   Core bridge (core) · Settings (core)
                          → serves the built-in Themes, fills missing keys from the built-in of the same
                            kind, and re-emits ThemesChanged when the chosen ids in Settings change
        │
Theme tokens              [NEW]        src/theme/theme-root.tsx · apply-theme.ts · appearance.ts · tokens.css
                          + ThemeRoot · applyTheme · applyAppearance
                          └ now uses   Core bridge (UI)
                          → ThemeRoot writes the one light/dark/System Theme stylesheet and the root
                            appearance, density and size attributes from the themes and settings resources
        │
Rail window shell         [NEW]        src/shell/shell.tsx · rail.tsx · panels.tsx · settings-panel.tsx · shell.css
                          + Shell · Rail · Sidebar · GitPanel · SettingsPanel · MODES · …
                          └ now uses   Core bridge (UI) · Theme tokens
                          → the prototype's window: titlebar strip with an empty slot, full rail, sidebar
                            with a real Settings panel, empty reading area, Git panel, ⌘⇧G and ⌘,
        │
App runtime               [NEW]        src-tauri/src/lib.rs · menu.rs · tauri.conf.json · package.json
                          + run · SettingsRequested
                          └ now uses   Core bridge (core) · Settings (core) · Theme catalog (core)
                          → starts the modules in order, restores the window frame, builds the native menu
                            whose Settings… reaches the UI as an event; app:install ships the .app

also touched: tooling config (Biome, Vite, tsconfig, Cargo, rustfmt, .ab-method/package.json) · generated bindings.ts · 2 lockfiles · icons · docs (tech-stack, 2 seams, tracker, review)
```

## Drift — planned vs actual

| Module | Planned | Actual | |
|---|---|---|---|
| Core bridge (UI) | `[NEW]` | `[NEW]` | as planned |
| Core bridge (core) | `[NEW]` | `[NEW]` | as planned |
| Settings (core) | `[NEW]` + `[CHANGED]` (ext. 1) | `[NEW]` | as planned |
| Theme catalog (core) | `[NEW]` (ext. 1) | `[NEW]` | as planned |
| Theme tokens | `[NEW]` + `[CHANGED]` (ext. 1) | `[NEW]` | as planned; gained `ThemeRoot` as its only public export, which the plan didn't name |
| Rail window shell | `[NEW]` | `[NEW]` | as planned |
| App runtime | `[NEW]` | `[NEW]` | **unplanned seam use** — M2's menu reaches the UI through a new bridge event, `SettingsRequested`; the plan gave App runtime no bridge dependency |

**Read**: the task landed where it was planned. The one surprise is small: the native menu became a Core bridge caller, so app-level actions (menu items, later global shortcuts) now flow to the UI as events. `.ab-method/package.json` was added only so the CommonJS docs gate survives the root `"type": "module"`.
