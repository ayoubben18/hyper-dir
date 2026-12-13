# Theme tokens

**Interface:**
- Components style themselves only with the CSS custom properties the Theme stylesheet and `src/theme/tokens.css` define (`--bg`, `--surface`, `--text`, `--accent`, `--p1`…`--p6` (`--p6` derived in `tokens.css`), `--font-ui`, `--font-code`, `--row-h`, `--code-size`, …).
- `<ThemeRoot>` (inside `CoreProvider`) is the only export of `src/theme/`: it reads the `themes` and `settings` resources, runs `applyTheme` and `applyAppearance`, and renders its children once both are loaded.
- `applyTheme({ light, dark })` writes the one Theme stylesheet: a light block, a dark block and a System block, from the resolved Themes of the `themes` resource. System switching stays pure CSS.
- `applyAppearance(settings)` maps **Settings** onto the root element (`data-theme` from **Appearance**, `data-density`, `data-size`).
- Core: `themes::Catalog` is the only reader of Theme files (today, only the built-ins). It fills missing keys from the built-in Theme of the same kind and resolves an unknown id to that built-in. The UI receives fully resolved Themes.

Invariants:
- A resolved Theme always has every key; the UI never falls back on its own.
- A Theme id is its file stem; built-in ids are `builtin/light` and `builtin/dark`.

**Files:**
- `src/theme/apply-theme.ts` — `applyTheme`, the Theme key → CSS property map
- `src/theme/appearance.ts` — `applyAppearance`
- `src/theme/theme-root.tsx` — `ThemeRoot`
- `src/theme/tokens.css` — density and text-size scales, derived `color-mix` values; no Theme colours or fonts
- `src-tauri/src/themes/` — catalog, Theme format, built-in Theme files

**Callers never:** write a literal colour, font family or font size in a component's styles; set `data-theme` / `data-density` / `data-size` or a Theme property themselves; read a Theme file outside `src-tauri/src/themes/`.
**Check:** `grep -rnE "#[0-9a-fA-F]{3,8}\b|font-family|font-size: *[0-9]|font:[^;]*([0-9](px|r?em|pt)|['\"])|setProperty\('--" src --include='*.css' --include='*.ts' --include='*.tsx' | grep -v '^src/theme/'`
**Status:** settled
