//! The two matchers: contents through the grep crates, file names through `nucleo-matcher`.
//! Offsets sent to the UI are UTF-16 code units, which is how JavaScript indexes strings.

use grep_matcher::Matcher;
use grep_regex::{RegexMatcher, RegexMatcherBuilder};
use grep_searcher::{BinaryDetection, Searcher, SearcherBuilder, Sink, SinkFinish, SinkMatch};
use nucleo_matcher::{
    Config, Utf32Str,
    pattern::{AtomKind, CaseMatching, Normalization, Pattern},
};
use std::{io, ops::Range};

use super::{Hit, Query, Span};

/// Most hits one file gives.
pub const FILE_HITS: u64 = 1000;
/// A compiled pattern may take this much memory, so a pathological one fails as
/// `invalidQuery` instead of exhausting it.
const COMPILED_LIMIT: usize = 10 * 1024 * 1024;
/// Characters of a line a snippet keeps, and of them at most `LEAD` before the first match.
const SNIPPET: usize = 200;
const LEAD: usize = 40;

/// Literal unless `regex`; smart case unless `match_case`. Fails with the pattern's error,
/// its cause alone ("unclosed group"), not the regex crate's multi-line report.
pub fn content(query: &Query) -> Result<RegexMatcher, String> {
    RegexMatcherBuilder::new()
        .fixed_strings(!query.regex)
        .case_smart(!query.match_case)
        .word(query.whole_word)
        .line_terminator(Some(b'\n'))
        .ban_byte(Some(b'\0'))
        .size_limit(COMPILED_LIMIT)
        .dfa_size_limit(COMPILED_LIMIT)
        .build(&query.text)
        .map_err(|error| cause(&error.to_string()))
}

/// The last line of the regex crate's report, without its `error: ` lead.
fn cause(report: &str) -> String {
    let last = report.trim().lines().last().unwrap_or(report);
    last.strip_prefix("error: ").unwrap_or(last).to_owned()
}

/// Every match on each line as `(line from 0, UTF-16 range)`, in reading order.
pub fn in_lines(matcher: &RegexMatcher, lines: &[String]) -> Vec<(u32, Span)> {
    let mut found = Vec::new();
    for (line, text) in lines.iter().enumerate() {
        for range in ranges(matcher, text.as_bytes()) {
            found.push((line as u32, utf16_span(text, 0, &range)));
        }
    }
    found
}

/// Searches a file's bytes: up to `FILE_HITS` matching lines, or `None` for a binary file (a
/// NUL byte anywhere the searcher read).
pub fn search(matcher: &RegexMatcher, bytes: &[u8]) -> Option<Vec<Hit>> {
    let mut searcher = searcher();
    let mut sink = Hits {
        matcher,
        hits: Vec::new(),
        binary: false,
    };
    // `search_reader` checks every buffer it fills for NUL; a slice search checks only the
    // start of the file.
    searcher.search_reader(matcher, bytes, &mut sink).ok()?;
    // At the hit cap the searcher stops reading, so the rest is checked for NUL here.
    let late_nul = sink.hits.len() >= FILE_HITS as usize && bytes.contains(&0);
    (!sink.binary && !late_nul).then_some(sink.hits)
}

fn searcher() -> Searcher {
    SearcherBuilder::new()
        .line_number(true)
        .binary_detection(BinaryDetection::quit(b'\0'))
        .max_matches(Some(FILE_HITS))
        .build()
}

struct Hits<'m> {
    matcher: &'m RegexMatcher,
    hits: Vec<Hit>,
    binary: bool,
}

impl Sink for Hits<'_> {
    type Error = io::Error;

    fn matched(&mut self, _: &Searcher, found: &SinkMatch<'_>) -> Result<bool, io::Error> {
        let bytes = found.bytes();
        let bytes = bytes.strip_suffix(b"\n").unwrap_or(bytes);
        let bytes = bytes.strip_suffix(b"\r").unwrap_or(bytes);
        let line = found.line_number().unwrap_or(0) as u32;
        let ranges = ranges(self.matcher, bytes);
        self.hits.push(snippet(line, bytes, &ranges));
        Ok(true)
    }

    fn finish(&mut self, _: &Searcher, finish: &SinkFinish) -> Result<(), io::Error> {
        self.binary = finish.binary_byte_offset().is_some();
        Ok(())
    }
}

/// Byte ranges of the non-empty matches in one line.
fn ranges(matcher: &RegexMatcher, line: &[u8]) -> Vec<Range<usize>> {
    let mut ranges = Vec::new();
    let _ = matcher.find_iter(line, |found| {
        if !found.is_empty() {
            ranges.push(found.start()..found.end());
        }
        true
    });
    ranges
}

/// The line as a snippet: indentation dropped, and a long line cut to `SNIPPET` characters
/// around the first match, with `…` where it was cut. Spans are relative to the snippet.
fn snippet(line: u32, bytes: &[u8], ranges: &[Range<usize>]) -> Hit {
    let (text, ranges) = decoded(bytes, ranges);
    let first = ranges.first().map_or(0, |range| range.start);
    let indent = text.len() - text.trim_start().len();
    let lead = (text[..first].char_indices().rev().nth(LEAD - 1)).map_or(0, |(at, _)| at);
    let start = indent.min(first).max(lead);
    let end = (text[start..].char_indices().nth(SNIPPET)).map_or(text.len(), |(at, _)| start + at);
    let cut_before = start > indent;
    let mut snippet = String::new();
    if cut_before {
        snippet.push('…');
    }
    snippet.push_str(&text[start..end]);
    if end < text.len() {
        snippet.push('…');
    }
    let base = u32::from(cut_before);
    let ranges = (ranges.iter())
        .filter(|range| range.start < end && range.end > start)
        .map(|range| {
            let clipped = range.start.max(start)..range.end.min(end);
            let span = utf16_span(&text[start..], start, &clipped);
            Span {
                start: base + span.start,
                end: base + span.end,
            }
        })
        .collect();
    Hit {
        line,
        text: snippet,
        ranges,
    }
}

/// The line as text, invalid UTF-8 replaced, with its byte ranges moved onto that text.
fn decoded(bytes: &[u8], ranges: &[Range<usize>]) -> (String, Vec<Range<usize>>) {
    if let Ok(text) = std::str::from_utf8(bytes) {
        return (text.to_owned(), ranges.to_vec());
    }
    let text = String::from_utf8_lossy(bytes).into_owned();
    let at = |offset: usize| boundary(&text, String::from_utf8_lossy(&bytes[..offset]).len());
    let ranges = (ranges.iter())
        .map(|range| at(range.start)..at(range.end))
        .collect();
    (text, ranges)
}

fn boundary(text: &str, mut at: usize) -> usize {
    at = at.min(text.len());
    while !text.is_char_boundary(at) {
        at -= 1;
    }
    at
}

/// `range` (bytes, counted from `offset` in the line `text` starts at) in UTF-16 units of `text`.
fn utf16_span(text: &str, offset: usize, range: &Range<usize>) -> Span {
    let units = |to: usize| text[..to - offset].encode_utf16().count() as u32;
    Span {
        start: units(range.start),
        end: units(range.end),
    }
}

/// Fuzzy matching over relative paths: letters in order, path-aware bonuses, and a bonus
/// when the file name alone matches.
pub struct Names {
    pattern: Pattern,
    matcher: nucleo_matcher::Matcher,
    chars: Vec<char>,
}

/// A path's score (higher ranks first) and the UTF-16 offsets of its matched characters.
pub struct NameMatch {
    pub score: u32,
    pub positions: Vec<u32>,
}

impl Names {
    /// Smart case; words separated by spaces must each match.
    pub fn new(query: &str) -> Self {
        Self {
            pattern: Pattern::new(
                query,
                CaseMatching::Smart,
                Normalization::Smart,
                AtomKind::Fuzzy,
            ),
            matcher: nucleo_matcher::Matcher::new(Config::DEFAULT.match_paths()),
            chars: Vec::new(),
        }
    }

    pub fn find(&mut self, path: &str) -> Option<NameMatch> {
        let mut indices = Vec::new();
        let haystack = Utf32Str::new(path, &mut self.chars);
        let score = self
            .pattern
            .indices(haystack, &mut self.matcher, &mut indices)?;
        indices.sort_unstable();
        indices.dedup();
        let name = &path[path.rfind('/').map_or(0, |slash| slash + 1)..];
        let haystack = Utf32Str::new(name, &mut self.chars);
        let bonus = (self.pattern.score(haystack, &mut self.matcher)).unwrap_or(0);
        // nucleo counts characters; JavaScript counts UTF-16 units.
        let units: Vec<u32> = (path.chars())
            .scan(0, |at, c| {
                let here = *at;
                *at += c.len_utf16() as u32;
                Some(here)
            })
            .collect();
        let positions = (indices.iter())
            .filter_map(|&index| units.get(index as usize).copied())
            .collect();
        Some(NameMatch {
            score: score + bonus,
            positions,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn query(text: &str) -> Query {
        Query {
            text: text.into(),
            regex: false,
            match_case: false,
            whole_word: false,
        }
    }

    #[test]
    fn a_bad_pattern_fails_with_its_cause_alone() {
        let bad = Query {
            regex: true,
            ..query("foo(bar")
        };
        assert_eq!(content(&bad).err().as_deref(), Some("unclosed group"));
    }

    fn spans(found: &[(u32, Span)]) -> Vec<(u32, u32, u32)> {
        (found.iter())
            .map(|(line, span)| (*line, span.start, span.end))
            .collect()
    }

    #[test]
    fn lines_match_literally_with_smart_case_and_utf16_offsets() {
        let lines = ["const Find = find(a.b);", "é FIND (find) a+b"].map(String::from);
        let found = in_lines(&content(&query("find")).unwrap(), &lines);
        assert_eq!(
            spans(&found),
            [(0, 6, 10), (0, 13, 17), (1, 2, 6), (1, 8, 12)]
        );
        let found = in_lines(&content(&query("Find")).unwrap(), &lines);
        assert_eq!(spans(&found), [(0, 6, 10)]);
        let found = in_lines(&content(&query("a+b")).unwrap(), &lines);
        assert_eq!(spans(&found), [(1, 14, 17)]);
    }

    #[test]
    fn toggles_turn_on_regex_match_case_and_whole_word_and_a_bad_pattern_is_an_error() {
        let lines = ["finder find Find"].map(String::from);
        let regex = Query {
            regex: true,
            ..query("f[a-z]+d")
        };
        assert_eq!(
            spans(&in_lines(&content(&regex).unwrap(), &lines)),
            [(0, 0, 4), (0, 7, 11), (0, 12, 16)]
        );
        let word = Query {
            whole_word: true,
            match_case: true,
            ..query("find")
        };
        assert_eq!(
            spans(&in_lines(&content(&word).unwrap(), &lines)),
            [(0, 7, 11)]
        );
        let bad = Query {
            regex: true,
            ..query("(")
        };
        assert!(content(&bad).is_err());
    }

    #[test]
    fn a_file_with_a_late_nul_byte_is_binary_and_long_lines_are_trimmed_around_the_match() {
        let matcher = content(&query("needle")).unwrap();
        let mut binary = b"needle\n".to_vec();
        binary.extend_from_slice(&b"x\n".repeat(100_000));
        binary.push(b'\0');
        assert!(search(&matcher, &binary).is_none());
        // The searcher stops reading at the per-file hit cap, well before this NUL.
        let mut capped = b"needle\n".repeat(FILE_HITS as usize + 1);
        capped.extend_from_slice(&b"x\n".repeat(100_000));
        capped.push(b'\0');
        assert!(search(&matcher, &capped).is_none());

        let long = format!(
            "    {}needle{}\nno\nneedle",
            "x".repeat(300),
            "y".repeat(300)
        );
        let hits = search(&matcher, long.as_bytes()).unwrap();
        assert_eq!(hits.len(), 2);
        assert_eq!(hits[0].line, 1);
        assert!(hits[0].text.starts_with('…') && hits[0].text.ends_with('…'));
        let span = &hits[0].ranges[0];
        let units: Vec<u16> = hits[0].text.encode_utf16().collect();
        let marked = String::from_utf16(&units[span.start as usize..span.end as usize]).unwrap();
        assert_eq!(marked, "needle");
        assert_eq!((hits[1].line, hits[1].text.as_str()), (3, "needle"));
    }

    #[test]
    fn names_rank_a_file_name_match_above_a_scattered_path_match() {
        let mut names = Names::new("main");
        let deep = names.find("src/models/app/index.ts").map(|m| m.score);
        let named = names.find("src/main.rs").unwrap();
        assert!(named.score > deep.unwrap_or(0));
        assert_eq!(named.positions, [4, 5, 6, 7]);
        assert!(names.find("docs/readme.md").is_none());
    }
}
