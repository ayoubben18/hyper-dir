# Theme tokens

**Interface:** components style themselves only with the CSS custom properties defined in `src/theme/tokens.css` (`--bg`, `--surface`, `--text`, `--accent`, `--row-h`, `--code-size`, `--font-ui`, …). `applyAppearance(settings)` maps **Settings** onto the root element (`data-theme` from **Appearance**, `data-density`, `data-size`); System follows macOS live. The native window appearance is the core's job, not this seam's.
**Files:**
- `src/theme/tokens.css` — light and dark values, density and text-size scales
- `src/theme/appearance.ts` — `applyAppearance`
**Callers never:** write a literal colour, font family or font size in a component's styles; set `data-theme` / `data-density` / `data-size` themselves.
**Check:** `grep -rnE "#[0-9a-fA-F]{3,8}\b|font-family|font-size: *[0-9]" src --include='*.css' --include='*.tsx' | grep -v '^src/theme/'`
**Status:** introducing
