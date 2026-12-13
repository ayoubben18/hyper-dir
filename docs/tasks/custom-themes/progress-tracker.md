# Task: Custom themes

**Status**: Brainstormed
**Type**: Full-stack
**Created**: 2026-12-13
**Roadmap**: mac-daily-driver (depends on app-foundation)

## Problem
The app ships only the built-in light and dark Themes. The user wants their own Themes (every colour and both fonts), edited as files and seen live.

## Outcome
A user drops or writes a Theme file in the themes folder, picks it as the Light Theme or Dark Theme in Settings, and every Window repaints whenever the file is saved. "New Theme from current" starts a complete file to edit.

## Constraints / Notes
- Look only: no app name, icon or About branding; no bundled font files; no raw CSS Themes.
- Theme file: `~/Library/Application Support/dev.hyperdir.app/themes/<id>.json`, `{ name, kind: "light"|"dark", colors: {…}, fonts: { ui, code } }`, every key optional except `kind`. Missing keys come from the built-in Theme of that kind; unknown keys and invalid colours are dropped with a warning.
- Id is the file stem; `name` is only the picker label (defaults to the stem). Built-in ids `builtin/light`, `builtin/dark` cannot collide with a stem.
- Fonts are names of fonts installed on the Mac; one not installed falls back to Geist with a note.
- Broken save: keep the last good version, show the error with its line. Deleted active Theme: built-in of that kind is shown, the choice is kept and marked missing, and it returns with the file. A file broken since launch has no last good version: it is listed with its error and not selectable.
- New Theme from current: writes every key, stem from the current Theme's name plus `-2`, `-3` on collision, then reveals the file in Finder.
- The native window appearance already follows Appearance; a Theme's kind always matches its side, so it needs no change.
- worktree-watching will also watch files: it pins the same `notify` version, and is the moment to extract one shared watcher if both look alike.

## Architecture
Fit, on a reshape done upstream. Planning this task moved built-in Themes into app-foundation as data: a core Theme catalog (`src-tauri/src/themes/`) with compiled-in `builtin/light.json` / `builtin/dark.json`, a `themes` live resource with the picker list and the resolved light and dark Themes, and `applyTheme` writing one stylesheet (seam: `docs/seams/theme-tokens.md`, design A). Built-in values never live in CSS, so no migration is needed here. User Theme files are more entries in that catalog: one path for every Theme, and "New Theme from current" can write any Theme's values. Unlocks: native consumers (the menu bar icon in always-on) read Theme colours from the core.

## Placement
- user Theme files, validation, last good version, missing state → extend the Theme catalog `src-tauri/src/themes/` (built by app-foundation; seam `docs/seams/theme-tokens.md`)
- `theme_create_from_current`, `themes_open_folder` → extend the Core bridge (two more commands on the `themes` feature module)
- folder watching → adopt `notify-debouncer-full@=0.8.0` (+ `notify@9.0.0`) inside `src-tauri/src/themes/` (checked 2026-12-13)
- colour validation → adopt `csscolorparser@=0.9.2` inside the catalog (checked 2026-12-13)
- installed-font check → adopt `fontdb@=0.24.0`, loaded lazily the first time a user Theme names a font (checked 2026-12-13)
- reveal file / open folder → adopt `tauri-plugin-opener@=2.7.3`, Rust side only (checked 2026-12-13)
- Theme pickers and buttons → extend the Settings panel; segmented-control row styles reused

## Adopt or Build
Checked 2026-12-13 (crates.io: latest stable, last release, recent downloads).

| Piece | Verdict | Library | Why |
| --- | --- | --- | --- |
| Folder watching | adopt | notify-debouncer-full 0.8.0 over notify 9.0.0 | released 2026-11-21, ~8.3M / ~72M recent downloads; merges editor save bursts (write temp + rename) into one event; MIT/Apache |
| ↳ | lost | notify-debouncer-mini 0.8.0 | healthy; no rename tracking, so atomic saves read as delete + create and would flash the missing state |
| ↳ | lost | raw notify | debouncing by hand |
| Colour validation | adopt | csscolorparser 0.9.2 | released 2026-11-19, ~19.8M recent; parses every CSS colour form; MSRV 1.85; MIT/Apache |
| ↳ | lost | hex-only check | a short function, but rejects `rgb()` / `hsl()` / named colours that CSS accepts |
| Installed fonts | adopt | fontdb 0.24.0 | released 2026-07-29, ~24.5M recent; reads system font families on macOS |
| ↳ | lost | font-kit 0.14.3 | last release 2025-05, heavier (rasterizer deps) |
| ↳ | lost | check in the UI (`document.fonts.check`) | unreliable for system fonts in WebKit |
| Reveal in Finder | adopt | tauri-plugin-opener 2.7.3 (crate only) | official; released 2026-11-10, ~10M recent |
| Theme format | build | serde + serde_json | typed struct, already in the stack |

## UI Spec
Tweak of the existing Settings panel; no prototype. Under the Appearance row:
- **Light Theme** and **Dark Theme** rows: a dropdown each listing built-in first, then user Themes of that kind by `name`. A missing choice shows "Ember (file missing)"; a file broken since launch is listed disabled with "invalid".
- Under a picker, one small line per problem of the chosen Theme: "ember.json: line 4, expected ','", "accnt: unknown key, ignored", "Inter not installed, using Geist".
- A row of two buttons: **New Theme from current**, **Open Themes folder**.

## Missions
- [ ] Mission 1: User Theme files, live — verify: build
  - themes folder created at startup; every `*.json` loaded into the catalog, validated (`csscolorparser`, `fontdb`), problems with line numbers, last good version per id, a missing chosen Theme falls back to the built-in of its kind and is marked
  - folder watched with `notify-debouncer-full`; any change re-resolves and emits `ThemesChanged` to every Window
  - `theme_create_from_current(kind)` writes a complete file under a free stem and reveals it; `themes_open_folder` (both through `tauri-plugin-opener`, Rust side)
  - Settings panel: user Themes in the Light Theme / Dark Theme pickers, problem lines, the two buttons

## Mission Summaries
_Filled in as each mission completes._

## Protected
_Filled in by the protect step after the last mission._
