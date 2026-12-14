# Post-Implementation Review: App foundation
**Reviewed**: 2026-12-13   **Scope**: missions 1–2 + protect / commits `f17d0ca..c44797a`

## Applied — safe fixes ✅ (commit e0956a2)
- [slop-defender] removed unused tokens `--radius-l` and `--dur` (nothing reads them) — src/theme/tokens.css
- [reusability-inspector] the theme test's colour-key list is now checked complete against `ThemeColors` (`satisfies Record<keyof ThemeColors, true>`), so a new Theme key can't slip past UC5 — src/theme/theme.test.ts

## Open — need your judgment ⬜
### ✅ [reusability-inspector] test dependencies adopted without a vetting row
- **Files**: package.json (`@testing-library/react` 16.3.3, `@testing-library/dom` 10.4.2, `happy-dom` 21.0.4)
- **Why it matters**: `rules/code.md` Placement asks every adopted library to be vetted (maintained, peers compatible with React 19.3 / Vitest 5); these were added by the protect step and recorded only under `## Protected`. `jsdom` was never weighed.
- **Suggested change**: run `adopt-or-build` for the UI test stack and add the rows to `## Adopt or Build`.
- **Resolved** (refactor/shell-settings): rows added to the tracker's `## Adopt or Build`; jsdom 31 lost on fit (needs Node ^24.15, the project runs 24.9).

### ✅ [slop-defender] JS ⌘, handler is unreachable while the native menu owns the accelerator
- **Files**: src/shell/shell.tsx:21
- **Why it matters**: two paths for one shortcut; the menu's `CmdOrCtrl+,` swallows the key before the webview, so a future shortcut change could edit the dead one.
- **Suggested change**: delete the `Comma` branch; ⌘, arrives via `SettingsRequested`. Not test-covered (shell is skipped), so left open.
- **Resolved** in 3a9b763: the keydown handler only catches ⌘⇧G.

### ✅ [reusability-inspector] Git rail button and panel header restate label and shortcut outside `MODES`
- **Files**: src/shell/rail.tsx:20, src/shell/panels.tsx:18
- **Why it matters**: renaming Git or changing ⌘⇧G takes two edits that can drift from the handler in shell.tsx.
- **Suggested change**: export a `GIT` descriptor `{ label, icon, keys }` from src/shell/modes.ts and use it in both. Shell has no tests, so left open.
- **Resolved** in 3a9b763: `GIT` (a `PanelLabel`) in modes.ts, used by the rail button and the Git panel header.

### ✅ [slop-defender, side note] Density and Text size change nothing visible yet
- **Files**: src/theme/tokens.css (`--row-h`, `--code-lh`, `--code-size`, `--prose-size`)
- **Why it matters**: the task's Outcome says the Settings panel changes density and text size live. The attributes and scales are applied, but no current component reads those tokens (there are no rows or code views yet), and `--ui-size*` is not scaled by `data-size`.
- **Suggested change**: decide whether text size should also scale the shell's `--ui-size*`; otherwise this resolves itself when project-registry / file views use `--row-h` and `--code-size`.
- **Resolved** in a5a915a: text size scales every `--ui-size*` too; density adds `--row-h-l` (Spotlight results) and `--row-pad` (Projects worktree rows); tested by loading tokens.css.

## Clean lenses
- cleaner-architecture: no findings. Checked: src/core/*, src/theme/*, src/shell/{modes,shell}, src-tauri/src/{bridge,error,lib,menu}.rs, settings/, themes/.

## Checked, dropped
- [cleaner-architecture] `Themes.revision` borrows the Settings revision — fine for built-ins only; custom-themes must add a catalog revision (recorded in Mission 2 summary).
- [cleaner-architecture] themes reacts to Settings via `SettingsChanged::listen_any` with a dedup mutex — dependency points the right way.
- [cleaner-architecture, slop-defender] `defineResource` is an identity and `apply: (payload) => payload` — prescribed by the core-bridge seam interface; it drives type inference.
- [all] the listen-then-close race guard in hooks.ts and resource.ts — two small copies with different lifetimes; extracting adds no depth.
- [slop-defender] `useResource` args machinery with no arg-taking resource — part of the seam interface.
- [reusability-inspector] atomic write in settings/store.rs — only copy today; extracting is speculative.

## Architecture sync
No open findings. Applied in place: new `docs/architecture/tech-stack.md`; core-bridge and theme-tokens seams moved to `settled` (both Checks empty); `ThemeRoot` added to theme-tokens; module setup and cross-module events added to core-bridge's Rust side.

## PR review
PR #1, 2026-12-13. Seams: 2 applied ✅. Rules: 1 resolved ✅. Security: clean.

- ✅ seams — `docs/seams/theme-tokens.md` described user Theme files and a folder watcher that don't exist yet; now describes the built-in catalog only.
- ✅ seams — the theme-tokens Check missed the `font:` shorthand; it now flags a literal size or quoted family in `font:` too.
- ✅ rules (needs-judgment) — built-in Theme ids `builtin/light` / `builtin/dark` are written in both `src-tauri/src/settings/mod.rs:33-34` and `src-tauri/src/themes/catalog.rs:86-87`. Renaming one leaves saved defaults matching no picker option, silently. Fix: let `themes` own the ids (constants or `builtin_id(kind)`) and have `Settings::default()` use them, or make the default "no choice" resolved by the catalog. The dependency direction (settings → themes, while themes listens to settings) is the design call. **Resolved** in 87043b5: `themes` owns `BUILTIN_LIGHT` / `BUILTIN_DARK`; `Settings::default()` uses them.

## PR review (#21, refactor/shell-settings)
Applied (refactor(shell-settings): PR review fixes): the Spotlight field's literal 17px now reads `--ui-size` and the theme-tokens doc lists its two Check exceptions [seams]; window-view doc says `AtLogin` [seams]; `Applied::follow` snapshots plain fields instead of `read()` (which spends a revision) and names `status_changed` / `hotkey_changed` [rules]; `ProjectsPanel` takes `onAddProject` / `onCloseAddCard` instead of a boolean `onAdding` [rules]. Security: clean. No open findings.
