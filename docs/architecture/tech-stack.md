# Tech stack

## Stack

Rust core in `src-tauri/`, React UI in `src/` (see ADR-0001). Exact pins; bump deliberately.

- **Shell:** Tauri 2.13.0 (`tauri`, `@tauri-apps/api`, `@tauri-apps/cli`); `tauri-build` 2. Rust edition 2024.
- **Core ↔ UI types:** `tauri-specta` =2.0.0-rc.30, `specta` =2.0.0-rc.29, `specta-typescript` =0.0.16. Generates `src/core/bindings.ts`; see the Core bridge seam.
- **Core:** `serde` 1, `serde_json` 1; `tauri-plugin-window-state` =2.5.1 (Rust only, no JS package).
- **UI:** React 19.3.1, TypeScript 7.0.2 (typecheck only), Vite 8.4.2 + `@vitejs/plugin-react` 6.3.1, build target `safari16`.
- **Fonts:** `@fontsource/geist-sans` and `@fontsource/geist-mono` 5.3.1, bundled; family names `Geist Sans`, `Geist Mono`.
- **Lint/format:** Biome 2.6.10 (UI), `rustfmt` + `clippy` (core).
- **Tooling:** pnpm, Node 24 (Vitest requires `^24`).

## Entry Points

**Tauri commands** (registered in `src-tauri/src/bridge.rs`, return `CoreResult<T>`):
- `settings_get` → `Settings`; `settings_update(changes: SettingsChanges)` → `Settings` (every field optional).
- `themes_get` → `Themes { revision, entries, light, dark }`.

**Events** (emitted to every Window):
- `SettingsChanged` after each saved update; `ThemesChanged` when the chosen light or dark Theme changes.
- `SettingsRequested` from the native menu's Settings… ⌘,; a stream, not state.

**pnpm scripts:**
- `pnpm tauri dev` — run the app (Vite on fixed port 1420).
- `pnpm app:install` — build the unsigned `.app` and copy it to `/Applications/hyper-dir.app`.
- `pnpm bindings` — regenerate `src/core/bindings.ts` (any debug launch also does).
- `pnpm format` — Biome write + `cargo fmt`.

## External Services

None. The app makes no network requests; the CSP allows only `'self'` (plus `data:` images and inline styles).

## Constraints

- Bundle identifier `dev.hyperdir.app`. Changing it orphans Settings.
- Settings: `~/Library/Application Support/dev.hyperdir.app/settings.json`, written atomically; an unreadable file is renamed `settings.json.bad` and defaults load.
- The window frame (position, size, maximized, fullscreen) is restored by `tauri-plugin-window-state`; decorations and visibility are never restored.
- Overlay titlebar: the main Window needs `core:window:allow-start-dragging` and `core:window:allow-internal-toggle-maximize` (`src-tauri/capabilities/default.json`).
- Unsigned build, `.app` bundle only: no `.dmg`, no auto-update.
- Closing the Window quits the app.

## Testing

- **UI:** Vitest, files `src/**/*.test.{ts,tsx}`. DOM tests start with `// @vitest-environment happy-dom` and use `@testing-library/react`; the core is faked with `<CoreProvider core={fakeCore(seed)}>` (exemplar: `src/core/resource.test.tsx`).
- **Core:** `#[cfg(test)] mod tests` beside the code (exemplar: `src-tauri/src/settings/store.rs`). `committed_bindings_are_current` fails when `bindings.ts` is stale.
- **Gate** (all must pass):
  - `pnpm typecheck` · `pnpm lint` · `pnpm build` · `pnpm test`
  - `cargo fmt --check --manifest-path src-tauri/Cargo.toml`
  - `cargo clippy --manifest-path src-tauri/Cargo.toml --all-targets -- -D warnings`
  - `cargo test --manifest-path src-tauri/Cargo.toml`
