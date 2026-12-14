# Theme tokens

**Interface:**
- Components style themselves only with the CSS custom properties the Theme stylesheet and `src/theme/tokens.css` define (`--bg`, `--surface`, `--text`, `--accent`, `--p1`…`--p6`, `--syn-<role>` (`--p6` and syntax roles derived in `tokens.css`), `--font-ui`, `--font-code`, `--row-h`, `--code-size`, …).
- `<ThemeRoot>` (inside `CoreProvider`) runs `applyTheme` and `applyAppearance` from the `themes` and `settings` resources; its children render once both load.
- `useShownTheme()` returns the Theme on screen, for renderers that take colour values (Mermaid). It and `<ThemeRoot>` are the only exports of `src/theme/`.
- `applyTheme({ light, dark })` writes the one Theme stylesheet: light, dark and System blocks from the resolved Themes. System switching stays pure CSS.
- `applyAppearance(settings)` maps **Settings** onto the root's `data-theme` (**Appearance**), `data-density` and `data-size`, which pick the row and text-size tokens in `tokens.css`.
- Core: `themes::Catalog` is the only reader of Theme files: the built-ins and every `*.json` in the themes folder, reloaded on each change. Missing keys and unusable ids fall back to the built-in Light or Dark of that kind. The UI receives resolved Themes, plus each picker entry's `status` and `problems`.

Invariants:
- A resolved Theme always has every key; the UI never falls back on its own.
- A Theme id is its file stem; built-ins are `builtin/<name>`; only `builtin/light` and `builtin/dark` are fallbacks. A test holds every built-in to WCAG AA contrast.
- Theme values reach a stylesheet, so a user file's colours pass only as canonical hex (`csscolorparser`), its fonts only as the built-in's, a system keyword (`ui-monospace`) or an installed family (`fontdb`); else a problem line.
- A file that stops parsing keeps its last good version. A file broken since launch is listed `invalid` and never resolves.

**Files:**
- `src/theme/apply-theme.ts` — `applyTheme`, the Theme key → CSS property map
- `src/theme/appearance.ts` — `applyAppearance`
- `src/theme/theme-root.tsx` — `ThemeRoot`; `src/theme/shown-theme.ts` — `useShownTheme`
- `src/theme/tokens.css` — density and text-size scales, derived `color-mix` values
- `src-tauri/src/themes/` — catalog (`catalog.rs`), user file validation (`file.rs`, `fonts.rs`), `Watch` and commands (`mod.rs`), built-ins (`builtin/`)

**Exceptions:** the masks' `#000` (alpha, not a colour) in `spotlight.css` and `reader.css`, and `spotlight.css`'s relative `0.9em`, match the Check.

**Callers never:** work out the shown Theme themselves; write a literal colour, font family or font size in a component's styles; set `data-theme` / `data-density` / `data-size` or a Theme property themselves; read a Theme file outside `src-tauri/src/themes/`.
**Check:** `grep -rnE "#[0-9a-fA-F]{3,8}\b|font-family|font-size: *[0-9]|font:[^;]*([0-9](px|r?em|pt)|['\"])|setProperty\('--|prefers-color-scheme" src --include='*.css' --include='*.ts' --include='*.tsx' | grep -v '^src/theme/'`
**Status:** settled
