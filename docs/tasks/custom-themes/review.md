# Post-Implementation Review: Custom themes
**Reviewed**: 2026-12-13   **Scope**: mission 1 + protect / commits 6fb83ef..84719e3

All three lenses clean — no findings.

## Checked, dropped
- [cleaner-architecture] Theme file format known by `BuiltinFile`, `file::read` and the `create_from` writer — the UC9 round-trip test catches drift; gain is locality only.
- [cleaner-architecture] `Current` in `themes/mod.rs` — fails the deletion test; `snapshot`/`resolve` would repeat in `themes_get` and `change`.
- [cleaner-architecture / slop-defender] `file::read` takes a built-in closure — the kind is known only after parsing, and it keeps `file.rs` off `Catalog`.
- [cleaner-architecture / reusability-inspector] `shownKind` in `settings-panel.tsx` repeats the System light/dark choice — one caller; System switching in `apply-theme.ts` stays pure CSS by the seam.
- [slop-defender] `file::edit` generic with `unreachable!`/`expect` — two callers; the unwraps are the round-trip's, not impossible-state guards.
- [slop-defender / reusability-inspector] `Themes_Serialize` / `ThemeEntry_Serialize` aliases in `src/core/themes.ts` — forced by specta's split, same as `registry.ts`.
- [reusability-inspector] per-test temp-folder helper, `opener_error`, two-arm kind `match`es — small and different fixtures/error types; a shared helper hides more than it saves.
- [reusability-inspector] `Current.revision` beside `Store`'s revision — in-memory event counter, never persisted; `Store` is the wrong abstraction.
- [reusability-inspector] `ThemesWatcher` as a shared watcher — deferred to worktree-watching per the tracker.
- [cleaner-architecture] `docs/seams/theme-tokens.md` still says "only the built-ins" — routed to sync-architecture.

## Architecture sync
Applied in place (commit below): tech-stack Entry Points (two commands, entry `status`/`problems`, `ThemesChanged` on file changes), Stack (four crates), Constraints (themes folder); theme-tokens seam interface, invariants (canonical colours, installed fonts, last good version) and files. Seam status unchanged: `settled`, Check empty.

### ✅ [needs-judgment] "Missing Theme" as a domain term → `/domain-model`
- **What**: a chosen Theme whose file is gone; the built-in of its kind shows and the choice is kept until the file returns (`ThemeStatus::Missing`). Mirrors **Missing project**.
- **Proposed**: add **Missing Theme** to `CONTEXT.md` Language after **Theme** (_Avoid_: deleted theme, broken theme), or keep it only in the seam doc.
- **Resolved** (docs/close-open-findings): **Missing Theme** in `CONTEXT.md` after **Theme**.

## PR review
PR #3, 2026-12-13. Seams: clean. Rules: 1 applied ✅, 1 open ⬜. Security: clean.

- ✅ rules — problem rows in the Theme pickers were keyed by their text, which isn't unique (a key unknown both at top level and in `colors` yields two identical lines → duplicate React keys). Now keyed by position (`src/shell/settings-panel.tsx`).
- ⬜ rules (needs-judgment) — problem lines from `src-tauri/src/themes/file.rs` don't name their section: `{ "accnt": …, "colors": { "accnt": … } }` gives "accnt: unknown key, ignored" twice. Prefixing nested ones (`colors.accnt: …`, `fonts.ui: …`) changes the message format the UI Spec shows; update UC3–UC5 expectations if adopted.
