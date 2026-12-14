use serde::{Deserialize, Serialize};
use specta::Type;
use std::{collections::HashMap, ffi::OsStr, os::unix::ffi::OsStrExt, path::PathBuf};

use super::worktree::Head;

/// Past this many, Changes are counted in `total` but not listed.
pub const MAX_CHANGES: usize = 5_000;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
pub struct WorktreeStatus {
    /// The branch, even one with no commits yet; detached carries the full sha.
    pub head: Head,
    /// `None` without one, or when its remote branch is gone.
    pub upstream: Option<Upstream>,
    /// In git's order (tracked by path, then untracked), at most `MAX_CHANGES`.
    pub changes: Vec<Change>,
    /// Every Change, those past the cap included.
    pub total: u32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
pub struct Upstream {
    /// As git shows it: `origin/main`.
    pub name: String,
    /// Commits on HEAD the Upstream lacks, and the reverse; from refs on disk, never fetched.
    pub ahead: u32,
    pub behind: u32,
}

/// One path git reports as changed. A path deleted in the index but present on disk is two
/// Changes with the same `path`: a staged `D` and an untracked `?`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
pub struct Change {
    /// Relative to the Worktree.
    pub path: PathBuf,
    /// The old path of a rename.
    pub from: Option<PathBuf>,
    /// The one letter for the Changes overview and the Files tree: `U` for a conflict, `?`
    /// untracked, else the staged side's `A` or `R` over the side not staged.
    pub letter: Letter,
    /// Against HEAD, both sides together; `None` for binary, conflicted and untracked files
    /// (the Git seam does not count those), and in a branch with no commits yet.
    pub lines: Option<Lines>,
    pub staged: Option<Side>,
    pub unstaged: Option<Side>,
}

/// One side of a Change: the index against HEAD (staged), or the files against the index
/// (not staged).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, Type)]
pub struct Side {
    pub letter: Letter,
    /// `None` for a binary file.
    pub lines: Option<Lines>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
pub struct Lines {
    pub added: u32,
    pub removed: u32,
}

/// A type change shows as `M`, a copy as `A`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
pub enum Letter {
    #[serde(rename = "M")]
    Modified,
    #[serde(rename = "A")]
    Added,
    #[serde(rename = "D")]
    Deleted,
    #[serde(rename = "R")]
    Renamed,
    #[serde(rename = "?")]
    Untracked,
    #[serde(rename = "U")]
    Conflicted,
}

/// `git status --porcelain=v2 -z --branch`, before line counts.
pub struct Parsed {
    pub status: WorktreeStatus,
    /// HEAD has a commit: false on a branch with no commits yet.
    pub born: bool,
}

/// Line counts by path from `git diff --numstat -z`; `None` for a binary file.
pub type Numstat = HashMap<PathBuf, Option<Lines>>;

pub fn parse(output: &[u8]) -> Parsed {
    let mut oid = String::new();
    let mut branch = None;
    let mut upstream_name = None;
    let mut ahead_behind = None;
    let mut changes = Vec::new();
    let mut fields = output.split(|byte| *byte == 0);
    while let Some(record) = fields.next() {
        match record.first() {
            Some(b'#') => {
                let header = String::from_utf8_lossy(record);
                let Some((key, value)) = header
                    .strip_prefix("# ")
                    .and_then(|header| header.split_once(' '))
                else {
                    continue;
                };
                match key {
                    "branch.oid" => oid = value.to_string(),
                    "branch.head" if value != "(detached)" => branch = Some(value.to_string()),
                    "branch.upstream" => upstream_name = Some(value.to_string()),
                    "branch.ab" => ahead_behind = parse_ahead_behind(value),
                    _ => {}
                }
            }
            Some(b'1') => changes.extend(tracked(record, 9, None)),
            Some(b'2') => {
                let from = fields.next().map(path);
                changes.extend(tracked(record, 10, from));
            }
            Some(b'u') => changes.extend(last_field(record, 11).map(|file| Change {
                letter: Letter::Conflicted,
                ..change(file)
            })),
            Some(b'?') => changes.extend(last_field(record, 2).map(|file| Change {
                letter: Letter::Untracked,
                ..change(file)
            })),
            _ => {}
        }
    }
    let born = oid != "(initial)";
    let head = match branch {
        Some(name) => Head::Branch { name },
        None => Head::Detached { sha: oid },
    };
    let upstream = upstream_name
        .zip(ahead_behind)
        .map(|(name, (ahead, behind))| Upstream {
            name,
            ahead,
            behind,
        });
    let total = changes.len() as u32;
    changes.truncate(MAX_CHANGES);
    Parsed {
        status: WorktreeStatus {
            head,
            upstream,
            changes,
            total,
        },
        born,
    }
}

/// Fills in line counts: each side from its own diff, `lines` from the one side changed, or
/// from `combined` (`git diff HEAD`) when both are.
pub fn count(
    status: &mut WorktreeStatus,
    staged: &Numstat,
    unstaged: &Numstat,
    combined: &Numstat,
) {
    let lines_of = |numstat: &Numstat, path| numstat.get(path).copied().flatten();
    for change in &mut status.changes {
        if let Some(side) = &mut change.staged {
            side.lines = lines_of(staged, &change.path);
        }
        if let Some(side) = &mut change.unstaged {
            side.lines = lines_of(unstaged, &change.path);
        }
        change.lines = match (change.staged, change.unstaged) {
            (Some(_), Some(_)) => lines_of(combined, &change.path),
            (Some(side), None) | (None, Some(side)) => side.lines,
            (None, None) => None,
        };
    }
}

/// `git diff --numstat -z`: `added\tremoved\tpath`, or for a rename `added\tremoved\t`
/// followed by the old and new paths as fields of their own; `-` counts for binary.
pub fn parse_numstat(output: &[u8]) -> Numstat {
    let mut numstat = Numstat::new();
    let mut fields = output.split(|byte| *byte == 0);
    while let Some(record) = fields.next() {
        let mut parts = record.splitn(3, |byte| *byte == b'\t');
        let (Some(added), Some(removed), Some(file)) = (parts.next(), parts.next(), parts.next())
        else {
            continue;
        };
        let file = if file.is_empty() {
            fields.next();
            match fields.next() {
                Some(new) => new,
                None => continue,
            }
        } else {
            file
        };
        let lines = count_of(added).zip(count_of(removed));
        numstat.insert(
            path(file),
            lines.map(|(added, removed)| Lines { added, removed }),
        );
    }
    numstat
}

/// A `1` (ordinary) or `2` (renamed or copied) record: `<type> <XY> ...` with the path
/// last of `field_count` space-separated fields.
fn tracked(record: &[u8], field_count: usize, from: Option<PathBuf>) -> Option<Change> {
    let file = last_field(record, field_count)?;
    let xy = record.get(2..4)?;
    let staged = letter(xy[0]).map(side);
    let unstaged = letter(xy[1]).map(side);
    let letter = match (staged, unstaged) {
        (Some(staged), _) if matches!(staged.letter, Letter::Added | Letter::Renamed) => {
            staged.letter
        }
        (_, Some(unstaged)) => unstaged.letter,
        (Some(staged), None) => staged.letter,
        (None, None) => return None,
    };
    Some(Change {
        from,
        letter,
        staged,
        unstaged,
        ..change(file)
    })
}

fn last_field(record: &[u8], field_count: usize) -> Option<&[u8]> {
    record
        .splitn(field_count, |byte| *byte == b' ')
        .nth(field_count - 1)
}

pub(super) fn letter(code: u8) -> Option<Letter> {
    match code {
        b'.' => None,
        b'A' | b'C' => Some(Letter::Added),
        b'D' => Some(Letter::Deleted),
        b'R' => Some(Letter::Renamed),
        b'U' => Some(Letter::Conflicted),
        _ => Some(Letter::Modified),
    }
}

fn side(letter: Letter) -> Side {
    Side {
        letter,
        lines: None,
    }
}

fn change(file: &[u8]) -> Change {
    Change {
        path: path(file),
        from: None,
        letter: Letter::Modified,
        lines: None,
        staged: None,
        unstaged: None,
    }
}

fn path(bytes: &[u8]) -> PathBuf {
    PathBuf::from(OsStr::from_bytes(bytes))
}

fn parse_ahead_behind(value: &str) -> Option<(u32, u32)> {
    let (ahead, behind) = value.split_once(' ')?;
    Some((
        ahead.strip_prefix('+')?.parse().ok()?,
        behind.strip_prefix('-')?.parse().ok()?,
    ))
}

fn count_of(field: &[u8]) -> Option<u32> {
    std::str::from_utf8(field).ok()?.parse().ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_branch_upstream_and_every_kind_of_change() {
        let output = b"# branch.oid 1111\0# branch.head main\0\
            # branch.upstream origin/main\0# branch.ab +2 -1\0\
            1 .M N... 100644 100644 100644 aa aa bin file\0\
            1 MM N... 100644 100644 100644 aa bb f.txt\0\
            1 AM N... 000000 100644 100644 00 bb added.txt\0\
            2 R. N... 100644 100644 100644 aa aa R100 new name.txt\0old.txt\0\
            u UU N... 100644 100644 100644 100644 aa bb cc both.txt\0\
            ? un tracked.txt\0";

        let Parsed { status, born } = parse(output);
        assert!(born);
        assert_eq!(
            status.head,
            Head::Branch {
                name: "main".into()
            }
        );
        assert_eq!(
            status.upstream,
            Some(Upstream {
                name: "origin/main".into(),
                ahead: 2,
                behind: 1
            })
        );
        let letters: Vec<_> = status
            .changes
            .iter()
            .map(|change| (change.path.to_str().unwrap(), change.letter))
            .collect();
        assert_eq!(
            letters,
            [
                ("bin file", Letter::Modified),
                ("f.txt", Letter::Modified),
                ("added.txt", Letter::Added),
                ("new name.txt", Letter::Renamed),
                ("both.txt", Letter::Conflicted),
                ("un tracked.txt", Letter::Untracked),
            ]
        );
        assert_eq!(status.changes[3].from, Some(PathBuf::from("old.txt")));
        assert_eq!(status.total, 6);
    }

    #[test]
    fn a_branch_with_no_commits_is_unborn_and_a_detached_head_carries_its_sha() {
        let unborn = parse(b"# branch.oid (initial)\0# branch.head main\0");
        assert!(!unborn.born);
        assert_eq!(unborn.status.upstream, None);

        let detached = parse(b"# branch.oid 2222\0# branch.head (detached)\0");
        assert_eq!(detached.status.head, Head::Detached { sha: "2222".into() });
    }

    #[test]
    fn past_the_cap_the_list_stops_and_the_total_stays_exact() {
        let mut output = b"# branch.oid 1111\0# branch.head main\0".to_vec();
        for n in 0..=MAX_CHANGES {
            output.extend_from_slice(format!("? file-{n}.txt\0").as_bytes());
        }

        let status = parse(&output).status;
        assert_eq!(status.changes.len(), 5_000);
        assert_eq!(status.total, 5_001);
    }

    #[test]
    fn numstat_reads_renames_by_their_new_path_and_binary_files_without_counts() {
        let numstat = parse_numstat(b"-\t-\tbin\x002\t0\tf.txt\x000\t3\t\0old.txt\0new name.txt\0");
        assert_eq!(numstat[&PathBuf::from("bin")], None);
        assert_eq!(
            numstat[&PathBuf::from("f.txt")],
            Some(Lines {
                added: 2,
                removed: 0
            })
        );
        assert_eq!(
            numstat[&PathBuf::from("new name.txt")],
            Some(Lines {
                added: 0,
                removed: 3
            })
        );
    }
}
