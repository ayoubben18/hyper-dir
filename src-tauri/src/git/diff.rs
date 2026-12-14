use serde::{Deserialize, Serialize};
use specta::Type;
use std::{ffi::OsStr, os::unix::ffi::OsStrExt, path::PathBuf};

use super::status::Letter;

/// Which two versions of a file a Diff compares.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum Against {
    /// The last commit against the working tree.
    #[default]
    All,
    /// The last commit against the index.
    Staged,
    /// The index against the working tree.
    NotStaged,
}

/// One version of a file git keeps.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Rev {
    /// The last commit.
    Head,
    /// The index (stage 0; a conflicted path has none).
    Index,
}

/// A blob's bytes, or only its size when it is over `content::limit` (never read).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Blob {
    Bytes(Vec<u8>),
    TooLarge { size: u64 },
}

/// What git reports changed in one file between two versions.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Diff {
    /// `Modified` covers a type change; `Conflicted` an unmerged path (diffed last commit
    /// against working tree whatever `Against` asked).
    pub letter: Letter,
    /// The old path, when git paired a rename.
    pub from: Option<PathBuf>,
    /// In order; with no context lines, so their counts are git's numstat.
    pub hunks: Vec<Hunk>,
    /// git found the content binary (a NUL byte, or a `binary` / `-diff` attribute): no hunks.
    pub binary: bool,
    /// The file mode changed (both sides exist and neither is a submodule).
    pub mode: Option<ModeChange>,
    /// Either side is a submodule: the commits it points at.
    pub submodule: Option<SubmoduleMove>,
}

/// A run of changed lines: `old_lines` removed at `old_start`, `new_lines` added at
/// `new_start`. Lines count from 1; a start with a zero count is the line before the run.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct Hunk {
    pub old_start: u32,
    pub old_lines: u32,
    pub new_start: u32,
    pub new_lines: u32,
}

/// git's octal modes, such as `100644` → `100755`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Type)]
pub struct ModeChange {
    pub old: String,
    pub new: String,
}

/// Full commit shas; `None` on the side where the submodule is absent.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Type)]
pub struct SubmoduleMove {
    pub old: Option<String>,
    pub new: Option<String>,
}

/// One `--raw -z` record: `:<old mode> <new mode> <old sha> <new sha> <status>` and its
/// path, or for a rename or copy the old path then the new.
#[derive(Debug, PartialEq, Eq)]
pub struct Raw {
    old_mode: String,
    new_mode: String,
    status: u8,
    from: Option<PathBuf>,
}

impl Raw {
    /// git paired the file with its old path.
    pub fn renamed(&self) -> bool {
        self.from.is_some()
    }
}

/// `git diff --raw -p -z -U0` output: the raw records, an empty field, then the patch.
pub struct Parsed {
    pub raw: Vec<Raw>,
    pub patch: Vec<u8>,
}

const SUBMODULE: &str = "160000";
const ABSENT: &str = "000000";

/// Splits the output; a raw record's paths are taken as bytes, so any file name reads.
pub fn parse(output: &[u8]) -> Parsed {
    let mut raw = Vec::new();
    let mut rest = output;
    loop {
        let Some(end) = rest.iter().position(|byte| *byte == 0) else {
            return Parsed {
                raw,
                patch: Vec::new(),
            };
        };
        let (record, after) = (&rest[..end], &rest[end + 1..]);
        rest = after;
        let Some(meta) = record.strip_prefix(b":") else {
            // The empty field between the raw records and the patch.
            break;
        };
        let fields: Vec<&[u8]> = meta.split(|byte| *byte == b' ').collect();
        let [old_mode, new_mode, _, _, status] = fields[..] else {
            break;
        };
        let status = status.first().copied().unwrap_or(b'M');
        let mut next_path = || {
            let end = rest
                .iter()
                .position(|byte| *byte == 0)
                .unwrap_or(rest.len());
            let path = PathBuf::from(OsStr::from_bytes(&rest[..end]));
            rest = rest.get(end + 1..).unwrap_or_default();
            path
        };
        let first = next_path();
        // A copy's source stays where it is: only a rename has an old path.
        let from = match status {
            b'R' | b'C' => {
                next_path();
                (status == b'R').then_some(first)
            }
            _ => None,
        };
        raw.push(Raw {
            old_mode: String::from_utf8_lossy(old_mode).into_owned(),
            new_mode: String::from_utf8_lossy(new_mode).into_owned(),
            status,
            from,
        });
    }
    Parsed {
        raw,
        patch: rest.to_vec(),
    }
}

/// The one file's Diff from its raw record and every patch section (a type change has two:
/// the old side deleted, the new added).
pub fn file(raw: &Raw, patch: &[u8]) -> Diff {
    let mut hunks = Vec::new();
    let mut binary = false;
    let (mut old_commit, mut new_commit) = (None, None);
    for line in patch.split(|byte| *byte == b'\n') {
        if let Some(header) = line.strip_prefix(b"@@ ") {
            hunks.extend(hunk(header));
        } else if line.starts_with(b"Binary files ") {
            binary = true;
        } else if let Some(sha) = line.strip_prefix(b"-Subproject commit ") {
            old_commit = Some(commit(sha));
        } else if let Some(sha) = line.strip_prefix(b"+Subproject commit ") {
            new_commit = Some(commit(sha));
        }
    }
    let submodule =
        (raw.old_mode == SUBMODULE || raw.new_mode == SUBMODULE).then_some(SubmoduleMove {
            old: old_commit,
            new: new_commit,
        });
    let mode = (submodule.is_none()
        && raw.old_mode != raw.new_mode
        && raw.old_mode != ABSENT
        && raw.new_mode != ABSENT)
        .then(|| ModeChange {
            old: raw.old_mode.clone(),
            new: raw.new_mode.clone(),
        });
    let letter = match raw.status {
        b'A' | b'C' => Letter::Added,
        b'D' => Letter::Deleted,
        b'R' => Letter::Renamed,
        b'U' => Letter::Conflicted,
        _ => Letter::Modified,
    };
    Diff {
        letter,
        from: raw.from.clone(),
        hunks,
        binary,
        mode,
        submodule,
    }
}

/// `-a[,b] +c[,d] @@ …`: a count left out is 1.
fn hunk(header: &[u8]) -> Option<Hunk> {
    let header = std::str::from_utf8(header).ok()?;
    let mut ranges = header.split(' ');
    let (old_start, old_lines) = range(ranges.next()?.strip_prefix('-')?)?;
    let (new_start, new_lines) = range(ranges.next()?.strip_prefix('+')?)?;
    Some(Hunk {
        old_start,
        old_lines,
        new_start,
        new_lines,
    })
}

fn range(range: &str) -> Option<(u32, u32)> {
    match range.split_once(',') {
        Some((start, count)) => Some((start.parse().ok()?, count.parse().ok()?)),
        None => Some((range.parse().ok()?, 1)),
    }
}

/// A submodule with changes of its own shows as `<sha>-dirty`.
fn commit(sha: &[u8]) -> String {
    let sha = String::from_utf8_lossy(sha);
    sha.trim_end_matches("-dirty").to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn diff_of(output: &[u8]) -> Diff {
        let Parsed { raw, patch } = parse(output);
        assert_eq!(raw.len(), 1);
        file(&raw[0], &patch)
    }

    #[test]
    fn hunks_read_with_a_left_out_count_as_one_and_a_zero_count_as_empty() {
        let diff = diff_of(
            b":100644 100644 aa 00 M\0f.txt\0\0diff --git a/f.txt b/f.txt\n\
            index aa..bb 100644\n--- a/f.txt\n+++ b/f.txt\n\
            @@ -2 +2 @@ a\n-b\n+B\n@@ -6,0 +7,2 @@ f\n+g\n+h\n@@ -9,3 +10,0 @@\n-x\n-y\n-z\n",
        );
        let hunk = |old_start, old_lines, new_start, new_lines| Hunk {
            old_start,
            old_lines,
            new_start,
            new_lines,
        };
        assert_eq!(
            diff.hunks,
            [hunk(2, 1, 2, 1), hunk(6, 0, 7, 2), hunk(9, 3, 10, 0)]
        );
        assert_eq!(
            (diff.letter, diff.binary, diff.mode, diff.submodule),
            (Letter::Modified, false, None, None)
        );
    }

    #[test]
    fn a_rename_keeps_its_old_path_and_a_content_line_that_looks_like_a_header_is_content() {
        let diff = diff_of(
            b":100644 100755 aa bb R075\0old name.txt\0new.txt\0\0\
            diff --git a/old name.txt b/new.txt\nsimilarity index 75%\n\
            @@ -4 +4 @@ z\n-Binary files x\n+@@ -1 +1 @@\n",
        );
        assert_eq!(diff.letter, Letter::Renamed);
        assert_eq!(diff.from, Some(PathBuf::from("old name.txt")));
        assert!(!diff.binary);
        assert_eq!(diff.hunks.len(), 1);
        assert_eq!(
            diff.mode,
            Some(ModeChange {
                old: "100644".into(),
                new: "100755".into()
            })
        );
    }

    #[test]
    fn binary_files_submodules_and_added_files_read_their_own_way() {
        let binary = diff_of(
            b":100644 100644 aa 00 M\0bin\0\0diff --git a/bin b/bin\nBinary files a/bin and b/bin differ\n",
        );
        assert!(binary.binary && binary.hunks.is_empty());

        let submodule = diff_of(
            b":160000 160000 aa 00 M\0sm\0\0diff --git a/sm b/sm\n@@ -1 +1 @@\n\
            -Subproject commit 1111\n+Subproject commit 2222-dirty\n",
        );
        assert_eq!(
            submodule.submodule,
            Some(SubmoduleMove {
                old: Some("1111".into()),
                new: Some("2222".into())
            })
        );
        assert_eq!(submodule.mode, None);

        let added = diff_of(
            b":000000 100644 00 00 A\0new\0\0diff --git a/new b/new\nnew file mode 100644\n@@ -0,0 +1 @@\n+n\n",
        );
        assert_eq!((added.letter, added.mode), (Letter::Added, None));
    }

    #[test]
    fn no_output_is_no_record() {
        let Parsed { raw, patch } = parse(b"");
        assert!(raw.is_empty() && patch.is_empty());
    }
}
