# Theme tokens

**Interface:**
- Components style themselves only with the CSS custom properties the Theme stylesheet and `src/theme/tokens.css` define (`--bg`, `--surface`, `--text`, `--accent`, `--p1`…`--p6`, `--syn-<role>` (`--p6` and syntax roles derived in `tokens.css`), `--font-ui`, `--font-code`, `--row-h`, `--code-size`, …).
- `<ThemeRoot>` (inside `CoreProvider`) is the only export of `src/theme/`: it reads the `themes` and `settings` resources, runs `applyTheme` and `applyAppearance`, and renders its children once both are loaded.
- `applyTheme({ light, dark })` writes the one Theme stylesheet: a light block, a dark block and a System block, from the resolved Themes of the `themes` resource. System switching stays pure CSS.
- `applyAppearance(settings)` maps **Settings** onto the root element (`data-theme` from **Appearance**, `data-density`, `data-size`). Density sets the row tokens (`--row-h`, `--row-h-l`, `--row-pad`, `--code-lh`); text size sets every `--ui-size*`, `--code-size`, `--prose-size`.
- Core: `themes::Catalog` is the only reader of Theme files: the built-ins and every `*.json` in the themes folder, reloaded on each change. It fills missing keys from, and resolves an unknown, invalid or missing id to, the fallback built-in of that kind. The UI receives fully resolved Themes, plus each picker entry's `status` and `problems`.

Invariants:
- A resolved Theme always has every key; the UI never falls back on its own.
- A Theme id is its file stem; built-ins are `builtin/<name>`; only `builtin/light` and `builtin/dark` are fallbacks. A test holds every built-in to WCAG AA contrast.
- Theme values reach a stylesheet, so a user file's colours pass only as canonical hex (`csscolorparser`) and its fonts only as the built-in's or an installed family (`fontdb`). Anything else is dropped with a problem line.
- A file that stops parsing keeps its last good version. A file broken since launch is listed `invalid` and never resolves.

**Files:**
- `src/theme/apply-theme.ts` — `applyTheme`, the Theme key → CSS property map
- `src/theme/appearance.ts` — `applyAppearance`
- `src/theme/theme-root.tsx` — `ThemeRoot`
- `src/theme/tokens.css` — density and text-size scales, derived `color-mix` values; no Theme colours or fonts
- `src-tauri/src/themes/` — catalog (`catalog.rs`), user file validation (`file.rs`, `fonts.rs`), `Watch` and commands (`mod.rs`), built-ins (`builtin/`)

**Exceptions:** `spotlight.css`'s mask `#000` (alpha, not a colour) and its relative `0.9em` match the Check.

**Callers never:** write a literal colour, font family or font size in a component's styles; set `data-theme` / `data-density` / `data-size` or a Theme property themselves; read a Theme file outside `src-tauri/src/themes/`.
**Check:** `grep -rnE "#[0-9a-fA-F]{3,8}\b|font-family|font-size: *[0-9]|font:[^;]*([0-9](px|r?em|pt)|['\"])|setProperty\('--" src --include='*.css' --include='*.ts' --include='*.tsx' | grep -v '^src/theme/'`
**Status:** settled
