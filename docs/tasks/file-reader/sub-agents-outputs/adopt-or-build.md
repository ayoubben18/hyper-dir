# Adopt or build: file reader

Checks ran on **2026-12-13** with `npm view`, `gh`, api.npmjs.org (weekly downloads), osv.dev and crates.io. Spikes ran in a scratch directory outside the repo (Node 24.9.0, TypeScript 7.0.2, React 19.3.1) and were deleted afterwards.

**Two pieces need a decision from you before planning** (details in "Questions"): whether to override the maintenance bar for `remark-gfm` + `rehype-sanitize`, and where highlighting runs.

## Stack (from the manifests)

- Tauri 2.13.0 (`tauri =2.13.0`, `@tauri-apps/api` 2.13.0), Rust edition 2024.
- React 19.3.1, `@types/react` 19.3.3, TypeScript 7.0.2 (typecheck only), Vite 8.4.2 with build target `safari16`, ESM (`"type": "module"`), Node 24, pnpm, Vitest 5.1.2 + happy-dom 21.0.4.
- CSP: `default-src 'self'; img-src 'self' data:; style-src 'self' 'unsafe-inline'`. No `blob:`, no `wasm-unsafe-eval`, no remote hosts.
- Project licence: none declared (`private: true`, no LICENSE file). Every candidate below is MIT, BSD-3-Clause or MPL-2.0/Apache-2.0, so none blocks.
- Seams that apply: Theme tokens (colours only through CSS custom properties; the syntax roles must become `--syn-*` properties written by `applyTheme`), Core bridge (file reads reach the UI only through `src/core/`).

## Pieces

| # | Piece | Hard? |
| --- | --- | --- |
| 1 | Syntax highlighting with CSS-variable colours, lazy per-language grammars, line-addressable tokens | hard |
| 2a | Markdown to React with GFM, source line positions, link/image/inline-code rewriting | hard |
| 2b | Heading ids (anchors) | trivial |
| 3 | Virtualized rows: file tree (10k+) and code lines (50k+, fixed height, scroll to line) | hard |
| 4 | Sanitizing raw HTML in Markdown | hard (security) |
| 5a | Binary detection (NUL in first 8 KB) | trivial |
| 5b | Lossy UTF-8 decoding | trivial (std) |
| 5c | Image MIME by extension | trivial |
| 5d | Image bytes to the UI (base64 data URL or raw IPC bytes) | trivial |

Nothing in `package.json` or `src/` covers pieces 1 to 4 today. `base64` is in `Cargo.lock` only transitively.

## Verdicts

| Piece | Verdict | Library | Why |
| --- | --- | --- | --- |
| 1 highlighting | **adopt** | `shiki@4.6.1` (+ `@shikijs/langs@4.6.1`, `@shikijs/themes` not needed) | Released 2026-12-07 (monthly cadence), 46.7M/wk, antfu + octref + orta active, issues answered same day, 0 OSV advisories, MIT, ESM + own types. Spike: `createCssVariablesTheme({ variablePrefix: "--syn-" })` emits `color: var(--syn-token-comment)` etc., no literal colours. `createJavaScriptRegexEngine()` is pure JS (`new RegExp`, no `eval`, no WASM), so the CSP needs no change. `createHighlighterCore` + `import("@shikijs/langs/<id>")` loads each grammar lazily as its own Vite chunk. `codeToTokens(code, { grammarState })` + `getLastGrammarState()` tokenizes in chunks: 1 MB TypeScript (24,384 lines) took 984 ms whole-file, 519 ms in 500-line chunks, 13 ms for the first chunk (Node V8; WKWebView's JSC will differ). TS 7.0.2 typecheck clean. |
| 1 highlighting | lost | `highlight.js@11.12.0` | Healthy (released 2026-08-12, 61.7M/wk, commits today), but fails **Fits**: no grammar-state continuation, so a virtualized view must highlight the whole file and split HTML across lines. |
| 1 highlighting | lost | `refractor@5.0.0` | Fails **Maintained**: last release and last commit 2025-03-11. |
| 1 highlighting | lost | `prismjs@1.30.0` | Fails **Fits**: v1 is a global script with no ESM export map or own types; v2 is `2.0.0-alpha.1` only. |
| 1 highlighting | lost | `@lezer/highlight@1.2.5` | Released 2026-09-28 (passes), but GitHub repo is archived (moved elsewhere) and it needs a Lezer parser per language: far fewer languages than TextMate grammars, so fails **Fits** on coverage for a reader of arbitrary repos. |
| 2a Markdown | **adopt (override needed: Maintained on `remark-gfm`)** | `react-markdown@10.1.0` + `remark-gfm@4.0.1` + `rehype-raw@7.0.0` | `react-markdown`: last release 2025-03-07 but human commits 2026-10-03 (mature library rule passes), 65.3M/wk, peer `react >=18`, ESM + types, 0 advisories. `rehype-raw`: commits 2026-12-05, 36.9M/wk, 0 advisories. **`remark-gfm` fails Maintained**: last release and commit 2025-02-10, single maintainer (wooorm); 82.8M/wk, 0 advisories. Spike: task lists, tables, strikethrough, autolinks render; `node.position.start.line` survives `rehype-raw` (h1 → 1, paragraph → 10); `urlTransform` rewrites `src`/`href`; a `code` component turned `` `src/main.ts` `` into a link. Fenced code reaches the `code` component with `className="language-ts"`, so it can call the piece 1 highlighter. |
| 2a Markdown | lost (alternative if no override) | `markdown-it@15.0.3` | Healthy (released 2026-10-16, 43.9M/wk, commits 2026-12-09, 0 advisories). Fits partly: `token.map` gives line ranges, tables/strikethrough/linkify built in, rewriting via renderer rules. But it renders an HTML string, so it needs DOMPurify + `dangerouslySetInnerHTML` (or `html-react-parser@6.1.12`), and task lists need a plugin that fails Maintained (`markdown-it-task-lists@2.1.1`, 2022) or a hand-written core rule. More glue than the unified stack. |
| 2a Markdown | lost | `marked@18.4.1` | Healthy and very active (released 2026-12-08, 150.8M/wk), but fails **Fits**: tokens carry `raw`, not line positions, so no "open at line". |
| 2a Markdown | lost | `micromark@4.0.3` direct | Healthy, but it outputs an HTML string with no positions; using it with positions means rebuilding `mdast-util-from-markdown` + `hast-util-to-jsx-runtime`, which is what `react-markdown` already is. |
| 2b heading ids | **build** | none | `rehype-slug@6.0.0` (last release 2023-08-31) and `github-slugger@2.0.0` (2022-10-27) both fail **Maintained**. A slug function with a per-document dedupe counter is about 10 lines inside the heading component. |
| 3 virtual rows | **adopt** | `@tanstack/react-virtual@3.14.34` | Released 2026-12-10, 50.2M/wk, several active maintainers (tannerlinsley, piecyk), peer `react ^19.0.0` ✓, ESM + types, 0 advisories. Headless: one hook serves both the fixed-height code view (`estimateSize` constant, `scrollToIndex(line, { align: "center" })`) and the flattened tree. |
| 3 virtual rows | lost | `react-window@2.5.6` | Healthy (released 2026-12-12, 9.1M/wk, peer React 19 ✓) but single maintainer (bvaughn), and it owns the row markup (`<List rowComponent>`), more friction with tree rows than a headless hook. Lost on weight of glue, not on a failed check. |
| 3 virtual rows | lost | `virtua@0.56.0` | Healthy and active (released 2026-11-25), but pre-1.0, single maintainer (inokawa: 1,909 of ~2,000 commits), 1.8M/wk. Lost on risk, not on a failed check. |
| 4 sanitizing | **adopt (override needed: Maintained)** | `rehype-sanitize@6.0.0` | **Fails Maintained**: last release 2023-08-26, last commit 2023-09-28; its engine `hast-util-sanitize@5.0.2` last released 2024-10-25. 26.9M/wk, 0 OSV advisories, single maintainer (wooorm). It is the only sanitizer that works on the hast tree `react-markdown` builds. Spike with `defaultSchema` + `details`/`summary` added: `script` and `iframe` dropped, `img`/`br`/`table`/`details` kept. **Gap found:** `<style>p{}</style>` lost its tag but its text `p{}` leaked into the page; add `style` to the schema's `strip` list. |
| 4 sanitizing | lost (pairs with markdown-it) | `dompurify@3.5.1` | Healthy (released 2026-12-02, 114.5M/wk, 0 advisories, MPL-2.0 OR Apache-2.0), but it sanitizes HTML strings or DOM, not hast, so it only fits the `markdown-it` path. |
| 5a binary detection | **build** | none | `bytes[..8192].contains(&0)`: one line in std. |
| 5b lossy UTF-8 | **covered** | std | `String::from_utf8_lossy`. |
| 5c image MIME | **build** | none | A `match` on the lowercase extension (png, jpg/jpeg, gif, webp, svg, ico, bmp, avif). `infer` (0.22.0, 2026-07) sniffs magic bytes but is not needed for extension lookup. |
| 5d image bytes | **covered (question)** | `tauri::ipc::Response` (in `tauri` 2.13.0), or `base64 =0.23.1` | `tauri-2.13.0/src/ipc/mod.rs:198` defines `pub struct Response` with `Response::new(body)`: a command can return raw bytes that arrive in JS as an `ArrayBuffer`, no base64. `base64` 0.23.1 is already in `Cargo.lock` (pulled by `wry`, `tauri-codegen`, `plist`, `reqwest`, `hyper-util`, `swift-rs`; 0.21.7 also present via `swift-rs`'s tree); released 2026-08-04, commits 2026-11-19, 679M recent downloads, 0 OSV advisories, MIT OR Apache-2.0, MSRV 1.71. Which one depends on how images reach `<img>`: see Questions. |

## Questions (architecture, not decided here)

1. **Override Maintained for `remark-gfm` and `rehype-sanitize`?** Both are finished, heavily used (82.8M/wk and 26.9M/wk), advisory-free, but have had no release or commit since 2025-02 and 2023-09. Without the override, the path is `markdown-it` + `dompurify` + `dangerouslySetInnerHTML` (or `html-react-parser`) + a hand-written task-list rule, which loses React components for link and code rewriting. My lean is the override, written as `adopt (override: Maintained, finished code with zero advisories)`.
2. **Where does highlighting run: a Web Worker or the main thread?** Whole-file tokenizing of 1 MB took about 1 s in the spike, which would freeze the UI on the main thread. Chunked tokenizing (500 lines in about 13 ms, carrying `grammarState`) works in either place: time-sliced on the main thread, or in a Worker that streams tokens per chunk. A Vite-bundled worker is a same-origin file, so `default-src 'self'` already allows it.
3. **Highlight eagerly or only visible lines?** Shiki's grammar state must flow from line 1, so jumping to line 40,000 needs every earlier chunk tokenized first. Options: tokenize the whole file in the background and show plain text until a chunk is ready, or cap highlighting above a size.
4. **How do images reach `<img>`?** The CSP allows only `'self'` and `data:` for images. (a) Rust base64-encodes into a `data:` URL: no CSP change, adds `base64 =0.23.1` as a direct dependency, about 33% larger IPC payload. (b) Raw bytes through `tauri::ipc::Response`, then a `blob:` URL: needs `blob:` added to `img-src`. (c) Tauri's asset protocol (`convertFileSrc`): needs the `asset:` scheme in the CSP and an asset scope, which widens what the webview may read. Images inside Markdown (relative `src`) go through the same choice via `urlTransform`.
5. **JS regex engine target.** `createJavaScriptRegexEngine({ target })` accepts `'auto' | 'ES2025' | 'ES2024' | 'ES2018'`; ES2024+ uses the RegExp `v` flag. The Vite build target is `safari16`, but the app runs on the system WKWebView. `'auto'` detects at runtime; pinning a target is a choice. `@shikijs/langs-precompiled@4.6.1` (released 2026-12-07) ships grammars already converted to JS regexes, which skips the runtime conversion; worth measuring against plain `@shikijs/langs`.

## What adopting changes

Install only after you agree, pinned exactly (no `^` or `~`):

```
pnpm add shiki@4.6.1 @shikijs/langs@4.6.1 @shikijs/engine-javascript@4.6.1 @shikijs/core@4.6.1
pnpm add react-markdown@10.1.0 remark-gfm@4.0.1 rehype-raw@7.0.0 rehype-sanitize@6.0.0   # if Q1 = override
pnpm add @tanstack/react-virtual@3.14.34
```

`shiki` alone is enough if importing through `shiki/core` and `shiki/engine/javascript`; the scoped packages are listed because `@shikijs/langs/<id>` is imported directly for lazy grammars (pnpm's strict layout needs direct deps). Rust: add `base64 = "=0.23.1"` only if Q4 picks data URLs.

Placement notes (seams to design in create-task, names are proposals):

- **Highlighter seam** (`src/highlight/` or similar): the only importer of `shiki`. Interface in the app's terms, for example `tokenize(text, languageId) → async iterator of line-token chunks`, where a token is `{ text, role }` and role is one of the Theme's syntax roles. The CSS-variables theme maps TextMate scopes to `--syn-token-*`; the seam renames those to the project's `--syn-*` role names. A Worker, if chosen in Q2, lives entirely behind this interface. Language detection from file path lives here too.
- **Theme tokens seam** (extend): add the ~9 syntax roles to `ThemeColors`, the Rust catalog and `COLOR_PROPERTIES` in `src/theme/apply-theme.ts`, so `--syn-*` come from the Theme like every other colour.
- **Markdown seam** (`src/markdown/`): the only importer of `react-markdown`, `remark-gfm`, `rehype-raw`, `rehype-sanitize`. Owns the sanitize schema (default + `details`, `summary`; `style` in `strip`), heading-id slugging (built), `urlTransform` for relative links and images, the inline-code path-to-link rule, and `data-line` from `node.position`. Fenced code blocks call the Highlighter seam, never `shiki` directly.
- **Virtual list**: one small wrapper over `useVirtualizer` (`src/ui/virtual-rows.tsx` or similar), used by both the code view and the tree, so a swap touches one file.
- **Rust file read** (`src-tauri/src/files/` or similar, behind the Core bridge): binary check, lossy decode, extension-to-MIME map, and image bytes per Q4. All std; no new crate unless Q4 picks base64.
