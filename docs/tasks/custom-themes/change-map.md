# Change Map: Custom themes

## Planned — 2026-12-13, at task creation
_Predicted from mission 1. Not edited afterwards; drift is measured against it._

```
Theme catalog (core)      [CHANGED]    M1
                          + theme_create_from_current · themes_open_folder
                          + user Theme files · validation problems · last good version · missing state
                          └ will use   Core bridge (core) · Settings (core)
                          → loads, validates and watches the themes folder, and republishes the
                            resolved Themes to every Window on each save
        │
Rail window shell         [CHANGED]    M1
                          └ will use   Core bridge (UI)
                          → Settings panel lists user Themes, shows their problems, and gets the
                            New Theme from current / Open Themes folder buttons
        │
Core bridge (core)        [TOUCHED]    M1
                          → registers the two new commands
        │
App runtime               [TOUCHED]    M1
                          → registers tauri-plugin-opener

also planned: Cargo deps (notify-debouncer-full, notify, csscolorparser, fontdb, tauri-plugin-opener) · generated bindings.ts
```

## Actual — 2026-12-13, after review + doc sync (6fb83ef..2134799)

```
Theme catalog (core)      [extended]   themes/catalog.rs · file.rs · fonts.rs · mod.rs
                          + theme_create_from_current · themes_open_folder · Catalog::open · reload · create_from · …
                          + BUILTIN_LIGHT · BUILTIN_DARK · ThemeStatus · ThemeEntry.status · ThemeEntry.problems
                          − Catalog::new
                          ▲ called by  Settings (core)
                          └ now uses   notify-debouncer-full · csscolorparser · fontdb · tauri-plugin-opener
                          → reads and watches the themes folder: validates each file (canonical hex colours,
                            installed fonts), keeps its last good version, lists invalid and missing Themes
                            with their problem lines, writes "New Theme from current", and emits
                            ThemesChanged on its own revision counter for every file or choice change
        │
Rail window shell         [extended]   settings-panel.tsx · settings-panel.test.tsx · shell.css
                          └ now uses   Core bridge (UI)
                          → the Theme pickers list user Themes with (invalid) / (file missing) labels and
                            the chosen Theme's problem lines; New Theme from current and Open Themes folder
        │
Settings (core)           [touched]    settings/mod.rs
                          └ now uses   Theme catalog (core)
                          → default Settings take the built-in ids from the catalog's constants
        │
Core bridge (UI)          [touched]    core/themes.ts · index.ts · bindings.ts (generated)
                          + ThemeStatus
                          → re-exports the Themes payload's serialize-side types, now that entries carry
                            a nullable kind
        │
Core bridge (core)        [touched]    bridge.rs
                          → registers the two new commands
        │
App runtime               [touched]    lib.rs
                          → registers tauri-plugin-opener; themes::setup now returns a Result

also touched: Cargo.toml · Cargo.lock (generated) · tech-stack.md · seams/theme-tokens.md · task docs
```

## Drift — planned vs actual

| Module | Planned | Actual | |
|---|---|---|---|
| Theme catalog (core) | `[CHANGED]` | `[extended]` | as planned; split into `file.rs` (one file's validation) and `fonts.rs` |
| Rail window shell | `[CHANGED]` | `[extended]` | as planned |
| Core bridge (core) | `[TOUCHED]` | `[touched]` | as planned |
| App runtime | `[TOUCHED]` | `[touched]` | as planned |
| Settings (core) | — | `[touched]` | **unplanned** — M1 fixed app-foundation's open review finding: `Settings::default()` now uses the catalog's `BUILTIN_*` ids instead of its own literals |
| Core bridge (UI) | tail (bindings.ts) | `[touched]` | **wider** — `ThemeEntry.kind` became optional, so specta split the type and `themes.ts` now aliases the `_Serialize` types, as `registry.ts` already does |

**Read**: the task landed where it was planned. The Settings reach is a deliberate fix of a recorded finding, and it settles the dependency direction (Settings reads the ids from the catalog); not a locality problem.
