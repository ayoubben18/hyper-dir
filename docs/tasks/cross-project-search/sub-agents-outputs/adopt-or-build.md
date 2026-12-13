# Adopt or build: cross-project search (health check)

Gathered 2026-12-13 from the crates.io API, `gh`, and osv.dev (`POST /v1/query`, ecosystem crates.io).
Spike crate: edition 2024, rustc 1.99.1, in the session scratchpad (not in the repo).
Stack: Rust 2024, rustc 1.99.1, Tauri 2.13.0, macOS, private (`publish = false`).

## Summary

| Piece | Verdict | Library |
|---|---|---|
| 1. Content matching | Adopt | grep-searcher 0.1.18 + grep-regex 0.1.15 + grep-matcher 0.1.10 |
| 2. Fuzzy file names | Adopt (conditional) | nucleo-matcher 0.3.1 |
| 3. Parallel + cancel | Build | `std::thread::scope` + `AtomicUsize` cursor + `AtomicBool` |
| 4. Identical content | Adopt (already in lockfile) | xxhash-rust 0.8.21, feature `xxh3`, `xxh3_128` |

## 1. Content matching

| Check | grep-searcher 0.1.18 | grep-regex 0.1.15 | grep-matcher 0.1.10 | regex 1.13.2 (alone) |
|---|---|---|---|---|
| Released | 2026-11-22 | 2026-11-22 | 2026-11-22 | 2026-11-18 |
| Cadence | 0.1.17 2026-07-15, 0.1.16 2025-10-22, 0.1.15 2025-10-16 | 0.1.14 2025-10-16, 0.1.13 2024-09-09 | 0.1.9 2026-07-15, 0.1.8 2025-10-16 | 1.13.1 07-15, 1.13.0 07-09, 1.12.4 06-09, 1.12.3 02-03 (2026) |
| Recent downloads (90d) | 14,208,357 | 13,953,899 | 14,652,658 | 398,185,553 |
| Licence | Unlicense OR MIT | Unlicense OR MIT | Unlicense OR MIT | MIT OR Apache-2.0 |
| MSRV | 1.96 | 1.96 | 1.96 | 1.65 |
| osv.dev | none | none | none | none |
| Repo | BurntSushi/ripgrep: pushed 2026-11-24, not archived, 71,030 stars, 100+ non-bot commits since 2026-06-13 (BurntSushi 22), ripgrep 16.0.0 released 2026-11-22, 83 open issues | same | same | rust-lang/regex: pushed 2026-11-18, 52 non-bot commits in 6 months, BurntSushi merging |
| Deps | bstr, encoding_rs, encoding_rs_io, grep-matcher, log, memchr, memmap2 | bstr, grep-matcher, log, regex-automata, regex-syntax | memchr | already in lockfile |

New crates vs `src-tauri/Cargo.lock`: grep-searcher, grep-regex, grep-matcher, bstr, encoding_rs, encoding_rs_io, simdutf8 and multiversion_no_op (both via encoding_rs). memchr, memmap2 0.9.12, regex-automata 0.4.19, regex-syntax 0.8.12, log, aho-corasick are already there. All small, no build scripts of note.

**Spike (passed).** `RegexMatcherBuilder::new().case_smart(true).word(true).fixed_strings(fixed)`, `SearcherBuilder::new().line_number(true).binary_detection(BinaryDetection::quit(b'\0'))`, `search_slice`, custom `Sink` whose `matched()` calls `matcher.find_iter(mat.bytes(), ..)` to get byte ranges within the line and `mat.line_number()`; `finish()` reads `SinkFinish::binary_byte_offset()`.

Input `fn login() {}\nlet x = Login + login;\nloginx not word\nLOGIN shout\n`:
- `login` (smart case, word): line 1 [(3,8)], line 2 [(8,13),(16,21)], line 4 [(0,5)]; `loginx` correctly excluded.
- `Login` (uppercase so case-sensitive): line 2 [(8,13)] only.
- regex `log\w+` word: also hits `loginx` on line 3 [(0,6)].
- `\0login\nlogin\n`: zero hits, `binary_byte_offset = Some(0)`.

**Surprise: binary detection on slices is shallow.** With 3 matching lines, 100 KB of text, then a NUL, then another matching line: `search_slice` reports 4 hits and `binary_byte_offset = None` (file treated as text). `search_reader` over the same bytes stops at the NUL with 3 hits. This matches the docs: for in-memory contents only a fixed region at the start plus matched lines are checked. Implication: use `search_path`/`search_reader` (or check the first block for NUL yourself, like git's 8000-byte heuristic), and always discard hits when `binary_byte_offset()` is `Some` because hits before the NUL are already emitted.

**regex alone loses:** it would need hand-written line splitting, line numbering, streaming buffer management across chunk boundaries, binary detection and the "word" wrapper. grep-searcher does all of this, costs ~8 small new crates, is maintained by the regex author, and MSRV 1.96 fits.

## 2. Fuzzy file-name matching

| Check | nucleo-matcher 0.3.1 | frizbee 0.13.0 | fuzzy-matcher 0.3.7 |
|---|---|---|---|
| Released | 2024-02-20 | 2026-08-13 | 2020-10-04 |
| Cadence | 0.3.0 2023-12-22; nothing since | 0.12.0 07-30, 0.11.0 07-13, 0.10.0 07-03, 0.9.0 04-04, 0.8.3 03-10 (2026): 5 breaking bumps this year | none since 2020 |
| Recent downloads | 7,047,158 | 275,394 | 10,477,203 |
| Reverse deps | 335 | 16 | n/a |
| Licence | **MPL-2.0 (weak, file-level copyleft)** | MIT | MIT |
| MSRV | not declared (spike builds on 1.99.1, edition 2024) | 1.89.0 | n/a |
| osv.dev | none | none | none |
| Repo | helix-editor/nucleo: pushed 2026-06-24, not archived, 1 human commit since 2026-06-13; 5 open PRs from 2026-07 to 2026-11 unmerged; issue #107 closed 2026-11; helix itself depends on `nucleo = "0.5.0"` (the high-level crate on top of nucleo-matcher) | saghen/frizbee: pushed 2026-11-18, 100+ commits in 6 months, issues answered and closed; `fix!: smith waterman alignment` merged 2026-11-17 after 0.13.0, so another breaking release is pending | lotabout/fuzzy-matcher: **archived**, last push 2024-06-29 |
| Deps | memchr (in lockfile), unicode-segmentation (in lockfile) | none required (serde optional) | thread_local |
| Path-aware | `Config::DEFAULT.match_paths()` sets `/` as the delimiter and start-of-path bonus | no path mode; any non-alphanumeric ASCII is a delimiter (bonus 4) | n/a |
| Algorithm | fzf-style, letters in order | Smith-Waterman, typo tolerant (default `max_typos: Some(0)` keeps all letters, in order) | skim v2 |

**Spike, query `lgnts`:**
- nucleo (match_paths, smart case): `src/auth/login.ts` score 105, indices [9,11,13,15,16] (l,g,n,t,s, correct); `src/legacy/gnats.rs` 109; `lib/logging/net/ts.go` 110; `README.md` no match.
- frizbee (default config, `match_list_indices`): `lib/logging/net/ts.go` 75, `src/auth/login.ts` 73 indices [16,15,13,11,9] (returned in **reverse order**), `src/legacy/gnats.rs` 73.
- Neither ranks the intended `login.ts` first. Neither scorer prefers the basename on its own; a basename bonus or a basename-first pass is ours to add regardless of choice.

**Why nucleo-matcher, conditionally.** It is the only candidate with an explicit path mode, the de facto Rust fzf scorer (335 reverse deps, 7.0M recent downloads), adds no new transitive crates, and builds on the exact toolchain. Conditions: (a) MPL-2.0 is file-level copyleft; using it unmodified as a dependency in a private app imposes nothing, but any patched copy of its files must stay MPL; (b) releases are stale (22 months) and PRs sit unmerged, so pin `=0.3.1` and treat it as frozen. If either condition is unacceptable, frizbee 0.13.0 is the fallback (MIT, active), at the cost of no path mode, typo-oriented scoring and a breaking release already pending.

**fuzzy-matcher loses:** archived repo, no release since 2020.

## 3. Parallel per-file work with cancellation

| Check | rayon 1.12.0 |
|---|---|
| Released | 2026-04-14; 1.11.0 2025-08-12 |
| Recent downloads | 202,975,540 |
| Licence / MSRV | MIT OR Apache-2.0 / 1.80 |
| osv.dev | none |
| Repo | rayon-rs/rayon: pushed 2026-10-27, 19 human commits in 6 months (cuviper), 197 open issues |
| Deps | rayon-core, either, crossbeam-deque, crossbeam-epoch, crossbeam-utils (none of rayon/rayon-core in lockfile) |

**Spike:** before rayon the process had 1 thread; after one `par_iter` it had **15** (14 pool workers), which stay resident (parked) for the life of the app. The `std::thread::scope` version (N workers pulling indices from a shared `AtomicUsize`, each checking an `AtomicBool` before every file) gave the same result in ~10 lines, and its threads exit when the search ends.

**Verdict: build.** Per-file work is coarse (read + search one file), so work-stealing buys nothing over an atomic cursor; cancellation is the same `AtomicBool` either way. Rayon adds 5 crates and a permanent idle pool to an always-open app. Revisit only if nested parallelism appears.

## 4. Identical-content check

| Check | xxhash-rust 0.8.21 | blake3 1.8.9 | std `DefaultHasher` |
|---|---|---|---|
| Released | 2026-11-15 (0.8.20 same day, 0.8.19 09-28, 0.8.18 07-21) | 2026-12-01 (1.8.8 11-26, 1.8.7 08-20) | std |
| Recent downloads | 68,440,689 | 78,304,522 | n/a |
| Licence | BSL-1.0 (permissive) | CC0-1.0 OR Apache-2.0 OR Apache-2.0 WITH LLVM-exception | n/a |
| MSRV | not declared; already compiles in this repo | not declared | n/a |
| osv.dev | none | none | n/a |
| Repo | DoumanAsh/xxhash-rust: pushed 2026-11-15, 12 human commits in 6 months, 3 open issues | BLAKE3-team/BLAKE3: pushed 2026-12-01, 23 human commits; "fix over-reads in AVX2 and AVX-512" merged 2026-11-30 | n/a |
| Deps | none; **already in lockfile** (via notify-debouncer-full) | arrayvec, cfg-if, constant_time_eq, cpufeatures + build dep `cc` (C/asm) | none |
| Output | 64 or 128 bit (`xxh3_64`, `xxh3_128`) | 256 bit, cryptographic | 64 bit SipHash-1-3, algorithm explicitly unspecified across Rust releases |

Features of 0.8.21: const_xxh3, const_xxh32, const_xxh64, large-input-test, std, xxh3, xxh32, xxh64. Enabling `xxh3` on our direct dependency is additive. Spike: `xxh3_128(b"hello")` = `b5e9c1ad071b3e7fc779cfaa5e523818`, stable across calls.

**Verdict: adopt xxhash-rust with `xxh3`, use `xxh3_128`.** 128 bits costs nothing extra and makes an accidental collision across a few hundred thousand files negligible (~n^2/2^129), which matters because the UI says "identical". If the claim must be exact, compare bytes within a group before labelling it; the hash only buckets.
- blake3 loses: new dependency with a C/asm build step, cryptographic strength not needed, and a memory-safety fix just landed in its SIMD code.
- `DefaultHasher` loses: 64-bit only, and std documents its algorithm may change between releases, so hashes are not stable if ever cached.
