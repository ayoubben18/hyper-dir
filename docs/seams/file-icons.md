# File icons

**Interface:**
- `<FileIcon name kind? open? />` from `src/file-icons/` is the only way a list shows a file's or folder's type icon. `name` is a base name (not a path); `kind` is `file` (default) or `folder`; `open` picks a folder's expanded icon. Decorative (`alt=""`), 14px, an `<img>` of a bundled SVG.
- `iconOf(name, kind, open)` (module-internal) maps a name to an icon id: whole file name, then a name family (`.env*`, `tsconfig.*.json`, `README*`…), then the longest known extension (`test.ts` over `ts`), else `file`; a folder by name, else `folder`; `-open` when open. Case is ignored.

Invariants:
- Icons are Material Icon Theme SVGs (`material-icon-theme`, MIT), imported one by one in `urls.ts`, so the bundle carries only the mapped icons (inlined as `data:` URLs, allowed by the CSP). `ICON_URLS` is typed `Record<IconId, string>`: an id without its SVG fails typecheck.
- Colours are the icon set's own, picked to read on light and dark Themes (`toml_light` for TOML); they are images, not Theme tokens.
- The mapping follows the set's own manifest, except every lockfile shows `lock`.

**Files:**
- `src/file-icons/icon-of.ts` — the name tables and `iconOf`
- `src/file-icons/urls.ts` — one import per icon, `ICON_URLS`
- `src/file-icons/file-icon.tsx` — `FileIcon`; `file-icons.css` — its size

**Callers never:** import `material-icon-theme` outside `src/file-icons/`; pick an icon from a name themselves.
**Check:** `grep -rlE "material-icon-theme|file-icons/(icon-of|urls)" src | grep -v '^src/file-icons/'`
**Status:** settled
