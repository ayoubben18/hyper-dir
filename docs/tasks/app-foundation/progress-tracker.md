# Task: App foundation

**Status**: Completed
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
| Component tests | adopt (vetted 2026-12-14, after the fact) | @testing-library/react 16.3.3 + @testing-library/dom 10.4.2 | released 2026-08-27 / 09-13, both latest; MIT; peers react ^19, @types/react ^19, dom ^10 ✓; engines node >=18 ✓. Renders through the public UI, as the tests need |
| DOM for tests | adopt (vetted 2026-12-14, after the fact) | happy-dom 21.0.4 | released 2026-10-20, latest; MIT; Vitest 5 peer `happy-dom: *` ✓; engines node >=20 ✓; computes custom properties from stylesheets (the tokens test reads them) |
| ↳ | lost (fit) | jsdom 31.3.0 | healthy (released 2026-12-13) but engines node ^24.15 and the project runs Node 24.9 |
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
- [x] Mission 1: App skeleton and the Core bridge, proven by Settings — verify: build
  - scaffold Tauri 2 + React + Vite + TS with pnpm at the pinned versions; identifier `dev.hyperdir.app`, app name hyper-dir; Biome, Vitest, clippy, rustfmt; `pnpm app:install` builds the unsigned `.app` and copies it to `/Applications`
  - `error.rs` (`CoreError { kind, message }`, `CoreResult`) and `bridge.rs` (the only tauri-specta Builder, bindings export, a test that fails when `src/core/bindings.ts` is stale)
  - `src-tauri/src/settings/`: `Settings { appearance, density, textSize, revision }` with defaults, load / save (atomic write, `.bad` fallback), `settings_get` / `settings_update` commands, `SettingsChanged` event emitted to every Window after save, native window appearance set from `appearance` on load and after every update
  - `src/core/`: `defineResource`, `useResource`, `useCommand`, `useCoreEvent`, `CoreProvider`, `tauriCore()`, `fakeCore(seed)`; the `settings` resource
- [x] Mission 2: Rail window shell, themed by Settings — verify: build
  - `src-tauri/src/themes/`: Theme format (`ThemeColors` with every prototype colour token incl. `p1`…`p5`, `ThemeFonts { ui, code }`), compiled-in `builtin/light.json` / `builtin/dark.json`, resolve-against-built-in; Settings gains `lightTheme` / `darkTheme` (defaults `builtin/light` / `builtin/dark`); `themes` resource (`themes_get` → `{ revision, entries, light, dark }`, `ThemesChanged` after Settings or the catalog change)
  - `src/theme/`: `apply-theme.ts` writes the Theme stylesheet (light, dark, System blocks) from the `themes` resource; `tokens.css` holds only density and text-size scales and derived values; Geist fonts; `applyAppearance` driven by the `settings` resource, System following macOS live
  - overlay titlebar, rail with every mode, sidebar panels (Settings real, with Light Theme / Dark Theme pickers listing the built-ins, the rest empty with their line), empty reading area, Git panel toggle, keyboard shortcuts ⌘, and ⌘⇧G
  - native menu with Settings… ⌘,
  - window frame restored through `tauri-plugin-window-state`

## Mission Summaries
### Mission 1: App skeleton and the Core bridge, proven by Settings
- **Files**: root `package.json`, `pnpm-lock.yaml`, `tsconfig.json`, `vite.config.ts` (Vitest config inside), `biome.json`, `index.html`, `.gitignore`; `src/` `main.tsx`, `App.tsx`; `src/core/` `bindings.ts` (generated), `core.ts`, `tauri-core.ts`, `fake-core.ts`, `provider.tsx`, `resource.ts`, `hooks.ts`, `settings.ts`, `index.ts`; `.ab-method/package.json`; `src-tauri/` `Cargo.toml`, `Cargo.lock`, `build.rs`, `tauri.conf.json`, `rustfmt.toml`, `capabilities/default.json`, `icons/` (placeholder), `src/main.rs`, `src/lib.rs`, `src/error.rs`, `src/bridge.rs`, `src/settings/mod.rs`, `src/settings/store.rs`
- **Built**: Tauri 2 app `dev.hyperdir.app` / `hyper-dir`. `CoreError { kind: io | ipc, message }`. `bridge.rs` is the only tauri-specta Builder (`ErrorHandlingMode::Result`), exports `src/core/bindings.ts` on every debug launch, and its test fails when the committed file is stale. Settings `{ appearance, density, textSize, revision }` load from `app_config_dir()/settings.json` (unreadable → renamed to `settings.json.bad`, defaults), save atomically (temp + rename), `revision + 1` per save; `settings_get`, `settings_update(changes: SettingsChanges)` (every field optional), `SettingsChanged` emitted to all Windows after the save; native appearance set app-wide with `AppHandle::set_theme` on load and after each update. UI: `defineResource`, `useResource`, `useCommand`, `useCoreEvent`, `CoreProvider`, `tauriCore()`, `fakeCore(seed)` with `emit`/`fail`, the `settings` resource; placeholder `App` shows the Appearance.
- **Verified**: `build` — `pnpm typecheck`, `pnpm lint`, `pnpm build`, `pnpm test` (no tests, passWithNoTests), `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings` (debug and release), `cargo test` (stale-bindings test passes; fails after appending to `bindings.ts`), `pnpm tauri build --bundles app` and `pnpm app:install` all green; seam Check prints nothing. Launching the built app with a corrupt `settings.json` moved it to `settings.json.bad` and kept running.
- **Not verified**: the placeholder UI rendering Settings in a live window (no screenshot of the app window was taken).
- **Integrates with**: read state with `useResource(settings)`; change it with `useCommand(c => c.settingsUpdate).run({ density: "roomy" })`. New Settings field: add it to `Settings`, its `Default`, `SettingsChanges` and `Settings::with`. New feature module: write `#[tauri::command]` fns returning `CoreResult<T>` and `#[derive(Event)]` structs, list them in `bridge::builder()`, then `pnpm bindings` (or any debug launch) regenerates `src/core/bindings.ts`; add a resource with `defineResource({ read, event, apply })` in `src/core/` and export it from `src/core/index.ts`. Event payloads must carry `revision: number`. Tests: `<CoreProvider core={fakeCore({ settingsGet: () => ... })}>`, then `core.emit("settingsChanged", ...)`.
- **Gotchas**: `@tauri-apps/cli` 2.13.1 and `@biomejs/biome` 2.6.11 exist; the pins (2.13.0, 2.6.10) were installed as asked. `tauri-build` resolved to 2.8.1 (not pinned). TypeScript 7.0.2 ships a `tsc` binary. A struct with `#[serde(default)]` exports as `X_Serialize` / `X_Deserialize` in the bindings (`disable_serde_phases` would make every field optional), so `src/core/settings.ts` re-exports `Settings_Serialize` as `Settings`. Tauri-level failures arrive as a bare string or a thrown `Error`; `tauriCore()` turns both into `kind: "ipc"`. `bindings.ts` is excluded from Biome so formatting never makes it look stale. `src-tauri/gen/` is ignored (Tauri regenerates the schemas). The root `"type": "module"` broke the CommonJS `check-docs.js`, so `.ab-method/package.json` sets `"type": "commonjs"` for that folder.

### Mission 2: Rail window shell, themed by Settings
- **Files**: root `package.json`, `pnpm-lock.yaml`; `src-tauri/` `Cargo.toml`, `Cargo.lock`, `tauri.conf.json`, `capabilities/default.json`, `src/lib.rs`, `src/bridge.rs`, `src/menu.rs`, `src/settings/mod.rs`, `src/themes/mod.rs`, `src/themes/catalog.rs`, `src/themes/builtin/light.json`, `src/themes/builtin/dark.json`; `src/core/` `bindings.ts` (generated), `themes.ts`, `index.ts`; `src/theme/` `apply-theme.ts`, `appearance.ts`, `tokens.css`, `theme-root.tsx`, `index.ts`; `src/shell/` `shell.tsx`, `rail.tsx`, `panels.tsx`, `settings-panel.tsx`, `modes.ts`, `icons.tsx`, `shell.css`; `src/main.tsx`; removed `src/App.tsx`
- **Built**: `themes::Catalog` (built-ins first, one per kind) reads Theme files as `{ name?, kind, colors?, fonts? }` and fills missing `colors` / `fonts` keys from the built-in of the same kind (`Catalog::read`, a JSON merge); `resolve(id, kind)` falls back to the built-in for an unknown id or one of the other kind. Settings gained `lightTheme` / `darkTheme` (defaults `builtin/light` / `builtin/dark`, also in `SettingsChanges`). `themes_get` → `Themes { revision, entries, light, dark }`; `ThemesChanged` is emitted by a Rust `SettingsChanged::listen_any` in `themes::setup` only when the chosen ids change; `Themes.revision` is the Settings revision. UI: `ThemeRoot` reads `themes` + `settings`, runs `applyTheme` (one `<style>`: `:root` light, `[data-theme="dark"]`, System under `prefers-color-scheme: dark`; also sets `color-scheme`) and `applyAppearance` (`data-theme`, `data-density` = compact/normal/roomy, `data-size` = small/medium/large), renders children once both are loaded. Geist Sans 400/500/600 and Geist Mono 400/500 bundled. Shell: overlay titlebar (38px, `data-tauri-drag-region` on strip and empty `[data-titlebar-slot]`), rail with every mode, sidebar (click the active mode or Hide to close), Settings panel (segmented radios + Light/Dark Theme `<select>`), placeholder panels, empty reader, Git panel; ⌘, and ⌘⇧G. Native menu (hyper-dir / Edit / Window); Settings… ⌘, emits `SettingsRequested`, the shell opens Settings via `useCoreEvent`. `tauri-plugin-window-state` restores position, size, maximized, fullscreen only.
- **Verified**: `build` — `pnpm typecheck`, `pnpm lint`, `pnpm build`, `pnpm test` (no tests), `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test` (stale-bindings test passes after `pnpm bindings`), `pnpm tauri build --bundles app` all green; both seam Checks print nothing. Launched the built app and screenshotted it: shell renders dark under System, ⌘, opens Settings through the menu, ⌘⇧G opens the Git panel, clicking Light repaints light and switches the native traffic lights, `.window-state.json` written on quit; traffic lights centred in the strip at `{ x: 14, y: 22 }`.
- **Not verified**: `ThemesChanged` reaching the UI (only one Theme per kind exists, so no picker change is possible yet); restoring a frame from a disconnected monitor.
- **Integrates with**: new sidebar panel → add a `Mode` to `src/shell/modes.ts` (label, icon, keys, `empty` line) and render it in `Sidebar` (`panels.tsx`); tabs go into `[data-titlebar-slot]` in `shell.tsx` (keep the slot's `data-tauri-drag-region` so empty strip space still drags). User Theme files → push them into `Catalog.themes` after the built-ins via `Catalog::read(stem, json)` (fills from the built-in of their kind), add a catalog revision to `Themes.revision` (sum with the Settings revision keeps it monotonic) and emit `ThemesChanged` from the watcher; `ThemesState` will need a `Mutex<Catalog>`. Theme colour keys → CSS properties live in `COLOR_PROPERTIES` (`apply-theme.ts`); a new Theme key needs a `ThemeColors` field, both built-in JSONs and a map entry. UI font sizes use `--ui-size*` tokens in `tokens.css`.
- **Gotchas**: Theme JSON key `match` is `match_` in Rust (`#[serde(rename = "match")]`). The menu's ⌘, accelerator swallows the keystroke before the webview, so ⌘, works through `SettingsRequested`; the JS ⌘, handler only covers non-menu contexts. `SettingsRequested` is emitted to every Window; window-views should target the focused one. Fontsource's family is `Geist Sans`, not `Geist`. The overlay titlebar needs `core:window:allow-start-dragging` and `core:window:allow-internal-toggle-maximize` (double-click zoom). Window-state flags exclude DECORATIONS/VISIBLE so a saved state cannot undo the overlay titlebar config. `--shadow-pop`, syntax and status `color-mix` tokens from the prototype are not ported yet (nothing uses them). All pinned versions resolved as asked.

## Protected
- UC1 An unreadable `settings.json` is kept aside as `settings.json.bad` and Settings start from defaults; missing fields take defaults, unknown fields are ignored; saved Settings load back unchanged → Settings store · `src-tauri/src/settings/store.rs` (tests module)
  red: skipped the `.bad` rename → "called `Result::unwrap()` on an `Err` value: … NotFound" · dropped `#[serde(default)]` on `Settings` → "left: … density: Normal … right: … density: Roomy" · save skipped the final rename → "left: … revision: 0 … right: … revision: 7" · green after restore
- UC2 A Settings update changes only the named fields and bumps `revision` → Settings module (`Settings::with`) · `src-tauri/src/settings/mod.rs` (tests module)
  red: kept the old revision → "left: … revision: 3 … right: … revision: 4" · ignored `density` → "left: … density: Normal … right: … density: Roomy" · green after restore
- UC3 A Theme missing keys takes them from the built-in of its kind; an unknown or wrong-kind id resolves to the built-in of that kind; both built-ins carry every key → Theme catalog · `src-tauri/src/themes/catalog.rs` (tests module)
  red: no built-in base when reading → "Error("missing field `bg`")" · `resolve` ignored kind → "left: "builtin/dark" right: "builtin/light"" · removed `p5` from `builtin/dark.json` → "built-in Theme is complete: Error("missing field `p5`")" · green after restore
- UC4 Core bridge resources: a payload no newer than the held revision is dropped; a change emitted while the first read is in flight wins; components share one listener, closed when the last unmounts; a failed read is an error state; a failed command surfaces as `error` without throwing → Core bridge seam (`useResource`, `useCommand`, `CoreProvider`, `fakeCore`) · `src/core/resource.test.tsx`
  red: removed the revision check → "expected { appearance: 'system', …(5) } to deeply equal …" (2 tests) · read before subscribing → same message on the in-flight test · no entry reuse → "expected 2 to be 1" · never unlisten → "expected +0 to be 1" · read errors swallowed → "expected { status: 'loading' } to deeply equal { status: 'error', … }" · command throws on failure → "Error: read-only volume" · green after restore
- UC5 `applyTheme` writes one stylesheet with light, dark and System blocks holding every Theme key, replaced on a second call; `applyAppearance` sets `data-theme`, `data-density`, `data-size` → Theme tokens seam · `src/theme/theme.test.ts`
  red: new `<style>` per call → "expected [ <style></style>, …(2) ] to have a length of 1 but got 3" · System block from the light Theme → "expected '@media (prefers-color-scheme: dark) {…' to contain ': dark-bg;'" · unmapped `p5` → "expected ':root { color-scheme: light; --bg: li…' to contain ': light-p5;'" · density set from text size → "expected 'small' to be 'roomy'" · green after restore

Skipped: shell rendering and styling, native menu wiring, `tauri-plugin-window-state` (framework), `ThemeRoot` (wiring of tested parts), `tauriCore()` adapter (needs a live Tauri runtime), the stale-bindings test (already exists). No defects found.
Dev dependencies added for the UI tests: `@testing-library/react` 16.3.3, `@testing-library/dom` 10.4.2, `happy-dom` 21.0.4 (environment set per file with `// @vitest-environment happy-dom`).
