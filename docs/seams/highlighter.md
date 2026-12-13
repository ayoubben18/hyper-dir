# Highlighter

**Interface:**
- `highlight(text, language) -> Highlighting`: starts colouring in the Highlighter's Web Worker and returns at once. `Highlighting` exposes `line(index) -> Token[] | null` (from 0; null = not coloured yet, render plain) and `subscribe(onChunk) -> unsubscribe`; `dispose()` cancels it. A null `language` never reaches the worker.
- `languageOf(path) -> Language | null` (extension and file-name rules; null = plain text); `languageOfFence(info)` the same for a Markdown fence's info word.
- `Token { text, role }`; `role` is one of the syntax roles (`keyword`, `string`, `comment`, `constant`, `function`, `parameter`, `punctuation`, `link`, `plain`), styled only by `var(--syn-<role>)` from `src/theme/tokens.css`.

Invariants:
- Colouring runs from line 1 in 500-line chunks, carrying grammar state forward, so a line is coloured only after every line above it. Text over the plain limit (~1 MB) is never sent.
- Grammars load lazily, one chunk per language, bundled with the app (no network). The regex engine is Shiki's pure-JS engine, so the CSP is unchanged.
- One worker per Window; a newer `highlight` for the same caller cancels the older one.

**Files:**
- `src/reader/highlight/` — the worker, the Shiki setup, `languageOf`, the role map
**Callers never:** import `shiki` or `@shikijs/*` outside `src/reader/highlight/`; write a syntax colour (a `--syn-*` value lives in `tokens.css`, derived from the Theme).
**Check:** `grep -rlE "from ['\"](shiki|@shikijs/)" src | grep -v '^src/reader/highlight/'`
**Status:** introducing
