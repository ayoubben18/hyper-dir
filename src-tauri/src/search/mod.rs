//! Search: file names and contents across a Window's shown Projects. What to search lives in
//! the Window view (`window_view_set_search`); this module reacts to `WindowViewChanged`,
//! runs one search per Window (a new one cancels the last), and sends its results to that
//! Window only, as a snapshot (`search_results`) then `SearchPatch`es. Files come from git's
//! list through Worktree files; results are never stored. `search_in_lines` is Find's
//! matcher, the same one contents use.

mod engine;
mod held;
mod live;
mod matcher;
mod runs;
mod source;

use serde::{Deserialize, Serialize};
use specta::Type;
use std::path::PathBuf;
use tauri::{AppHandle, WebviewWindow};
use tauri_specta::Event;

use crate::blocking::off_main;
use crate::error::CoreResult;
use runs::results;
pub use runs::setup;

/// What to match, as Find and the Spotlight type it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct Query {
    pub text: String,
    /// Off: `text` is literal.
    pub regex: bool,
    /// Off: smart case, case-insensitive unless `text` has an uppercase letter.
    pub match_case: bool,
    pub whole_word: bool,
}

/// One search result. Paths are relative to each Worktree; `worktrees` lists the copies it
/// stands for in the Window's Worktree order (Main worktree first).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum SearchEntry {
    /// The path matches the query fuzzily, in every Worktree listed. `positions`: the UTF-16
    /// offsets of its matched characters; a higher `score` ranks first.
    #[serde(rename_all = "camelCase")]
    Name {
        key: String,
        project: PathBuf,
        path: PathBuf,
        worktrees: Vec<PathBuf>,
        positions: Vec<u32>,
        score: u32,
    },
    /// The file's matching lines, by line; the copies listed are byte-identical.
    #[serde(rename_all = "camelCase")]
    Content {
        key: String,
        project: PathBuf,
        path: PathBuf,
        worktrees: Vec<PathBuf>,
        hits: Vec<Hit>,
    },
    /// The Worktree's files could not be listed; `message` says why.
    #[serde(rename_all = "camelCase")]
    Unlisted {
        key: String,
        project: PathBuf,
        worktree: PathBuf,
        message: String,
    },
}

impl SearchEntry {
    pub fn key(&self) -> &str {
        let (Self::Name { key, .. } | Self::Content { key, .. } | Self::Unlisted { key, .. }) =
            self;
        key
    }
}

/// A matching line: `line` from 1; `text` the snippet shown (indentation dropped, a long line
/// cut around the first match with `…`); `ranges` the matches in it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
pub struct Hit {
    pub line: u32,
    pub text: String,
    pub ranges: Vec<Span>,
}

/// UTF-16 offsets, end exclusive.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
pub struct Span {
    pub start: u32,
    pub end: u32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum Status {
    /// Nothing to search: an empty query, or the Spotlight closed.
    Idle,
    /// `files` searched so far.
    Running {
        files: u32,
    },
    /// `capped`: each cap that left results out, names before hits; empty when none did.
    Done {
        capped: Vec<Cap>,
    },
    InvalidQuery {
        message: String,
    },
}

/// A limit on one run's results; past it, the rest are left out.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum Cap {
    /// Only the best `limit` names.
    Names { limit: u32 },
    /// Only the first `limit` matching lines, across every file.
    Hits { limit: u32 },
}

impl Cap {
    fn names() -> Self {
        Self::Names {
            limit: engine::NAMES as u32,
        }
    }

    fn hits() -> Self {
        Self::Hits {
            limit: engine::TOTAL_HITS as u32,
        }
    }

    /// Every cap, in the order `Status::Done` lists them.
    fn all() -> [Self; 2] {
        [Self::names(), Self::hits()]
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(tag = "op", rename_all = "camelCase")]
pub enum Op {
    Upsert { entry: SearchEntry },
    Remove { key: String },
    Status { status: Status },
}

/// The calling Window's current results.
#[derive(Debug, Clone, Serialize, Deserialize, Type)]
pub struct SearchResults {
    /// From `revision::next()` at the read.
    pub revision: u32,
    /// The run they belong to, and the last patch of it they include.
    pub run: u32,
    pub seq: u32,
    pub entries: Vec<SearchEntry>,
    pub status: Status,
}

/// A change to one Window's results, to that Window only. A patch older than what the UI
/// holds (`run`, then `seq`) is dropped; `reset` (a run's first, `seq` 0) clears the
/// entries before its ops apply.
#[derive(Debug, Clone, Serialize, Deserialize, Type, Event)]
pub struct SearchPatch {
    pub revision: u32,
    pub run: u32,
    pub seq: u32,
    pub reset: bool,
    pub ops: Vec<Op>,
}

/// A match in `search_in_lines`: `line` from 0, `start`/`end` UTF-16 offsets into it.
#[derive(Debug, Clone, Serialize, Deserialize, Type)]
pub struct LineMatch {
    pub line: u32,
    pub start: u32,
    pub end: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum FoundInLines {
    /// Every non-empty match, in reading order; none for an empty query.
    Found {
        matches: Vec<LineMatch>,
    },
    InvalidQuery {
        message: String,
    },
}

/// The calling Window's results: the snapshot a `SearchPatch` builds on.
#[tauri::command]
pub fn search_results(app: AppHandle, window: WebviewWindow) -> CoreResult<SearchResults> {
    Ok(results(&app, window.label()))
}

/// Matches `query` in the lines a view shows (a file's lines, rendered blocks), as content
/// search does.
#[tauri::command]
pub async fn search_in_lines(lines: Vec<String>, query: Query) -> CoreResult<FoundInLines> {
    off_main(move || {
        if query.text.is_empty() {
            return Ok(FoundInLines::Found {
                matches: Vec::new(),
            });
        }
        Ok(match matcher::content(&query) {
            Ok(matcher) => FoundInLines::Found {
                matches: (matcher::in_lines(&matcher, &lines).into_iter())
                    .map(|(line, span)| LineMatch {
                        line,
                        start: span.start,
                        end: span.end,
                    })
                    .collect(),
            },
            Err(message) => FoundInLines::InvalidQuery { message },
        })
    })
    .await
}
