# Task: App foundation

**Status**: Validated
**Type**: Full-stack
**Created**: 2026-12-12
**Roadmap**: mac-daily-driver (root task)

## Problem
hyper-dir has a chosen design (`docs/prototypes/rail-git.html`) and a stack decision (ADR-0001) but no app. Every other roadmap task needs a window to live in, a way for the UI to reach the core, a Theme and persisted Settings.

## Outcome
`pnpm app:install` puts hyper-dir in `/Applications`. It opens one Window laid out like the Rail prototype: an overlay titlebar with the traffic lights and an empty tab strip, the full rail, a sidebar, an empty reading area and a hideable Git panel. The Settings panel changes Appearance (Light / Dark / System, which picks the light or dark Theme), the light and dark Theme (built-in only until custom-themes), density and text size live; Settings and the window frame survive a relaunch.

## Constraints / Notes
- Bundle identifier `dev.hyperdir.app`; Settings live in `~/Library/Application Support/dev.hyperdir.app/settings.json`. Changing the identifier orphans Settings.
- Unsigned build, no `.dmg`, no auto-update (roadmap out of scope).
- Overlay titlebar (`titleBarStyle: Overlay`, hidden title, traffic lights inset to the prototype's 38px strip); tabs sit right of the lights in later tasks.
- Rail shows every prototype button (Files, Search, Changes, Projects, Git, Window, Settings); unbuilt panels show one line naming the task that fills them.
- Settings now: Appearance, light and dark Theme, density, text size. Diff style and worktree detection join with diff-viewer and worktree-watching; `Settings` grows by one field per task without touching the rest.
- Appearance System follows macOS live. The core sets the native window appearance (traffic lights, menus) itself whenever Settings load or change; the UI never calls the Tauri window API.
- Window frame (position, size, monitor) restored on relaunch, falling back to the main screen.
- Unreadable `settings.json`: keep it aside as `settings.json.bad`, start from defaults, never crash. Unknown fields are ignored; missing fields take defaults.
- Geist and Geist Mono are bundled; the app makes no network requests.
- Closing the Window quits the app until always-on.
- Prototype icons (inline SVG paths) are reused as-is.

## Architecture
Fit (greenfield). Target: a Rust core (`src-tauri/`) of feature modules, each owning its state, commands and events, all registered in one `bridge.rs`; a React UI (`src/`) that reaches the core only through the Core bridge (`src/core/`) and styles itself only through Theme tokens (`src/theme/`). Settings is the first feature module and the first live resource, so the bridge is exercised end to end from day one. Later tasks add feature modules (registry, watch, git, search) and resources without touching the shell.

## Placement
- Core bridge → introduce `src/core/` + `src-tauri/src/bridge.rs`, `error.rs` (seam: `docs/seams/core-bridge.md`, design B "live resources")
- typed commands/events → adopt `tauri-specta@=2.0.0-rc.30`, `specta@=2.0.0-rc.29`, `specta-typescript@=0.0.16` behind the Core bridge (checked 2026-12-12)
- Settings → introduce `src-tauri/src/settings/` (serde_json file, revision counter) + a `settings` resource in `src/core/`
- Appearance, density, text size → introduce `src/theme/` (seam: `docs/seams/theme-tokens.md`, design A "one stylesheet for both sides", chosen in custom-themes planning 2026-12-13)
- built-in Themes → introduce the Theme catalog `src-tauri/src/themes/` with `builtin/light.json` and `builtin/dark.json` (prototype values) and a `themes` resource; moved here from custom-themes so built-ins are data from the first commit and custom-themes only adds user files
- window frame → adopt `tauri-plugin-window-state@2.5.1` (Rust only), registered in the core at startup (checked 2026-12-12)
- native window appearance → extend `src-tauri/src/settings/` (applied on load and on every update)
- fonts → adopt `@fontsource/geist-sans@5.3.1`, `@fontsource/geist-mono@5.3.1`, imported by `src/theme/` (checked 2026-12-12)
- lint/format → adopt `@biomejs/biome@2.6.10`; Rust `clippy` + `rustfmt` (checked 2026-12-12)
- rail / sidebar mode, Git panel open → React state in the shell (build)
- base stack pinned at install (see ## Adopt or Build): Tauri 2.13.0, React 19.3.1, Vite 8.4.2 + @vitejs/plugin-react 6.3.1, TypeScript 7.0.2, Vitest 5.1.2

## Adopt or Build
Checked 2026-12-12.

| Piece | Verdict | Library | Why |
| --- | --- | --- | --- |
| Typed commands/events | adopt | tauri-specta =2.0.0-rc.30 (+ specta =2.0.0-rc.29, specta-typescript =0.0.16) | generates TS for commands and events from Rust; released 2026-12-08, ~1.2M recent downloads, no advisories, MIT, tauri >=2.13 ✓. Risk: single maintainer, v2 still RC |
| ↳ | lost | ts-rs 12.0.1 | healthy, types only; hand-written wrappers per command and event |
| ↳ | lost | hand-written | every command written twice; drift found at runtime |
| Window frame | adopt | tauri-plugin-window-state 2.5.1 (crate only) | official; monitor fallback built in; released 2026-11-30, ~3.1M recent downloads. The JS package is not needed: the Rust side restores the frame |
| Shell runtime | adopt (ADR-0001) | tauri 2.13.0, @tauri-apps/api + @tauri-apps/cli 2.13.0 | released 2026-11-28; Apache-2.0/MIT |
| UI framework | adopt (ADR-0001) | react + react-dom 19.3.1, @types/react 19.3.3, @types/react-dom 19.3.0 | released 2026-12-10 |
| Bundler | adopt | vite 8.4.2 + @vitejs/plugin-react 6.3.1 | released 2026-12-08 / 12-02; plugin peer vite ^8 ✓; engines node >=22.12 ✓ (Node 24.9) |
| Language | adopt (ADR-0001) | typescript 7.0.2 | stable since 2026-07-08; Vite and Vitest transpile without tsc, so TS 7 is only the typechecker; specta-typescript emits plain TS |
| UI tests | adopt | vitest 5.1.2 | released 2026-12-10; peer vite ^8 ✓, engines node ^24 ✓ |
| Settings storage | build | serde_json (via Tauri) | typed struct, one file, ~40 lines |
| ↳ | lost | tauri-plugin-store 2.5.1 | healthy; untyped key-value aimed at the UI, would need a wrapper |
| Lint/format | adopt | @biomejs/biome 2.6.10 | one tool, ~31.8M weekly; independent of TS 7 compiler |
| ↳ | lost | eslint 10.17 + Prettier | healthy; 3+ packages, typescript-eslint support for TS 7 unverified |
| Fonts | adopt | @fontsource/geist-sans + geist-mono 5.3.1 | self-hosted, OFL, ~377k weekly |
| ↳ | lost (fit) | geist 1.10.0 | peer-depends on Next.js |
| UI state | build | React state | two values; zustand would be speculative |

## UI Spec
Design supplied: `docs/prototypes/rail-git.html` (prototype step skipped). Copy its layout, token values and Settings rows; not its code.
- Titlebar: 38px overlay strip, draggable, empty `[data-titlebar-slot]` right of the traffic lights.
- Rail (68px): Files, Search ⌘⇧F, Changes, Projects, separator, (Project avatars arrive later), spacer, Git ⌘⇧G, Window ⌘N, Settings ⌘,. Active mode highlighted.
- Sidebar (300px): one panel per mode. Settings has segmented controls for Appearance (Light / Dark / System), Density (Compact / Normal / Roomy), Text size (Small / Medium / Large). Other modes: header plus one line, e.g. "Files arrive with project registry."
- Reading area: empty state.
- Git panel (336px, right): toggled by the rail button and ⌘⇧G; empty-state line.
- Native menu: hyper-dir (About, Settings… ⌘,, Quit), Edit (copy, select all), Window.

## Missions
- [ ] Mission 1: App skeleton and the Core bridge, proven by Settings — verify: build
  - scaffold Tauri 2 + React + Vite + TS with pnpm at the pinned versions; identifier `dev.hyperdir.app`, app name hyper-dir; Biome, Vitest, clippy, rustfmt; `pnpm app:install` builds the unsigned `.app` and copies it to `/Applications`
  - `error.rs` (`CoreError { kind, message }`, `CoreResult`) and `bridge.rs` (the only tauri-specta Builder, bindings export, a test that fails when `src/core/bindings.ts` is stale)
  - `src-tauri/src/settings/`: `Settings { appearance, density, textSize, revision }` with defaults, load / save (atomic write, `.bad` fallback), `settings_get` / `settings_update` commands, `SettingsChanged` event emitted to every Window after save, native window appearance set from `appearance` on load and after every update
  - `src/core/`: `defineResource`, `useResource`, `useCommand`, `useCoreEvent`, `CoreProvider`, `tauriCore()`, `fakeCore(seed)`; the `settings` resource
- [ ] Mission 2: Rail window shell, themed by Settings — verify: build
  - `src-tauri/src/themes/`: Theme format (`ThemeColors` with every prototype colour token incl. `p1`…`p5`, `ThemeFonts { ui, code }`), compiled-in `builtin/light.json` / `builtin/dark.json`, resolve-against-built-in; Settings gains `lightTheme` / `darkTheme` (defaults `builtin/light` / `builtin/dark`); `themes` resource (`themes_get` → `{ revision, entries, light, dark }`, `ThemesChanged` after Settings or the catalog change)
  - `src/theme/`: `apply-theme.ts` writes the Theme stylesheet (light, dark, System blocks) from the `themes` resource; `tokens.css` holds only density and text-size scales and derived values; Geist fonts; `applyAppearance` driven by the `settings` resource, System following macOS live
  - overlay titlebar, rail with every mode, sidebar panels (Settings real, with Light Theme / Dark Theme pickers listing the built-ins, the rest empty with their line), empty reading area, Git panel toggle, keyboard shortcuts ⌘, and ⌘⇧G
  - native menu with Settings… ⌘,
  - window frame restored through `tauri-plugin-window-state`

## Mission Summaries
_Filled in as each mission completes._

## Protected
_Filled in by the protect step after the last mission._
