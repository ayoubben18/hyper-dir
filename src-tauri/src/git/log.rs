use serde::{Deserialize, Serialize};
use specta::Type;
use std::{collections::HashSet, ffi::OsStr, os::unix::ffi::OsStrExt, path::PathBuf};

use super::status::{Letter, Lines, Numstat, letter};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
pub struct Commit {
    /// Abbreviated, as git shows it.
    pub sha: String,
    pub subject: String,
    /// Committer time, in Unix seconds.
    pub time: f64,
    /// The Upstream lacks it ("Not pushed yet"). Never true without an Upstream.
    pub unpushed: bool,
}

/// The `log` format: full sha, short sha, committer time, subject. With `-z` every field ends
/// in NUL, so a subject can hold anything but a NUL.
pub const FORMAT: &str = "--format=%H%x00%h%x00%ct%x00%s";

/// Parses `git log -z` in `FORMAT`; `unpushed` holds full shas.
pub fn parse(output: &[u8], unpushed: &HashSet<String>) -> Vec<Commit> {
    let text = String::from_utf8_lossy(output);
    let fields: Vec<&str> = text.split('\0').collect();
    fields
        .as_chunks::<4>()
        .0
        .iter()
        .map(|commit| Commit {
            sha: commit[1].to_string(),
            subject: commit[3].to_string(),
            time: commit[2].parse().unwrap_or(0.0),
            unpushed: unpushed.contains(commit[0]),
        })
        .collect()
}

/// Most files one commit lists; `CommitDetails::total` stays exact.
pub const MAX_COMMIT_FILES: usize = 1000;

/// One commit in full, as the Git panel opens it.
#[derive(Debug, Clone, PartialEq, Serialize, Type)]
pub struct CommitDetails {
    /// Full.
    pub sha: String,
    pub author: String,
    pub email: String,
    /// Author time, in Unix seconds.
    pub time: f64,
    /// Subject, then the body, as written; trailing blank lines dropped.
    pub message: String,
    /// What it changed, against its first parent (a merge too), in git's order; at most
    /// `MAX_COMMIT_FILES`.
    pub files: Vec<CommitFile>,
    /// Files it changed, all of them.
    pub total: u32,
    /// Lines added and removed over all of them; binary files count none.
    pub lines: Lines,
}

/// One file a commit changed. `letter` is `M`, `A`, `D` or `R` (a copy is `A`, a type change
/// `M`); `lines` is `None` for a binary file.
#[derive(Debug, Clone, PartialEq, Serialize, Type)]
pub struct CommitFile {
    pub path: PathBuf,
    /// The old path of a rename or copy.
    pub from: Option<PathBuf>,
    pub letter: Letter,
    pub lines: Option<Lines>,
}

/// The `show -s` format for `details`: full sha, author name, email, author time, message.
pub const DETAILS_FORMAT: &str = "--format=%H%x00%an%x00%ae%x00%at%x00%B";

/// A commit from `git show -s -z` in `DETAILS_FORMAT`, `git show -z --name-status` and the
/// numstat of the same diff; `None` when the header is cut short.
pub fn details(header: &[u8], names: &[u8], numstat: &Numstat) -> Option<CommitDetails> {
    let text = String::from_utf8_lossy(header);
    let mut fields = text.splitn(5, '\0');
    let (sha, author, email, time, message) = (
        fields.next()?,
        fields.next()?,
        fields.next()?,
        fields.next()?,
        fields.next()?,
    );
    let mut files = Vec::new();
    let mut total = 0;
    let mut records = names.split(|byte| *byte == 0).filter(|r| !r.is_empty());
    while let Some(status) = records.next() {
        let paired = matches!(status.first(), Some(b'R' | b'C'));
        let first = records.next()?;
        let (from, path) = match paired {
            true => (Some(first), records.next()?),
            false => (None, first),
        };
        total += 1;
        if files.len() < MAX_COMMIT_FILES {
            let path = PathBuf::from(OsStr::from_bytes(path));
            files.push(CommitFile {
                lines: numstat.get(&path).copied().flatten(),
                from: from.map(|from| PathBuf::from(OsStr::from_bytes(from))),
                letter: letter(*status.first()?)?,
                path,
            });
        }
    }
    Some(CommitDetails {
        sha: sha.to_string(),
        author: author.to_string(),
        email: email.to_string(),
        time: time.trim().parse().unwrap_or(0.0),
        // `-z` ends the record in NUL.
        message: (message.trim_end_matches(|c: char| c == '\0' || c.is_whitespace())).to_string(),
        files,
        total,
        lines: (numstat.values().flatten()).fold(
            Lines {
                added: 0,
                removed: 0,
            },
            |sum, l| Lines {
                added: sum.added + l.added,
                removed: sum.removed + l.removed,
            },
        ),
    })
}

/// The `for-each-ref` format for `upstream`.
pub const UPSTREAM_FORMAT: &str = "--format=%(HEAD)%00%(upstream)%00%(upstream:track,nobracket)";

/// The full ref of the checked-out branch's Upstream, from `git for-each-ref refs/heads` in
/// `UPSTREAM_FORMAT`; `None` when detached, without one, or when its remote branch is gone.
pub fn upstream(output: &[u8]) -> Option<String> {
    String::from_utf8_lossy(output).lines().find_map(|line| {
        let mut fields = line.split('\0');
        let (Some("*"), Some(upstream), track) = (fields.next(), fields.next(), fields.next())
        else {
            return None;
        };
        (!upstream.is_empty() && track != Some("gone")).then(|| upstream.to_string())
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn subjects_keep_odd_characters_and_unpushed_commits_are_marked() {
        let output = b"aaaa1111\0aaaa\x001700000000\0fix: a\ttab, \"quotes\" | pipes\0\
            bbbb2222\0bbbb\x001600000000\0first\0";
        let unpushed = HashSet::from(["aaaa1111".to_string()]);

        let commits = parse(output, &unpushed);
        assert_eq!(commits.len(), 2);
        assert_eq!(commits[0].subject, "fix: a\ttab, \"quotes\" | pipes");
        assert_eq!(commits[0].time, 1_700_000_000.0);
        assert!(commits[0].unpushed);
        assert_eq!(commits[1].sha, "bbbb");
        assert!(!commits[1].unpushed);
    }

    #[test]
    fn a_commits_details_keep_its_body_and_pair_a_rename_with_its_counts() {
        let header = b"aaaa1111\0Ada\0ada@example.invalid\x001700000000\0fix: a thing\n\nWhy it was broken.\n\n";
        let names = b"M\0src/a.rs\0R087\0old.md\0new.md\0A\0logo.png\0";
        let numstat = Numstat::from([
            (
                "src/a.rs".into(),
                Some(Lines {
                    added: 3,
                    removed: 1,
                }),
            ),
            (
                "new.md".into(),
                Some(Lines {
                    added: 1,
                    removed: 1,
                }),
            ),
            ("logo.png".into(), None),
        ]);

        let commit = details(header, names, &numstat).unwrap();
        assert_eq!(commit.sha, "aaaa1111");
        assert_eq!(commit.author, "Ada");
        assert_eq!(commit.time, 1_700_000_000.0);
        assert_eq!(commit.message, "fix: a thing\n\nWhy it was broken.");
        assert_eq!(commit.total, 3);
        assert_eq!(
            commit.lines,
            Lines {
                added: 4,
                removed: 2
            }
        );
        let files: Vec<_> = (commit.files.iter())
            .map(|f| {
                (
                    f.path.to_str().unwrap(),
                    f.from.is_some(),
                    f.letter,
                    f.lines,
                )
            })
            .collect();
        assert_eq!(
            files,
            [
                (
                    "src/a.rs",
                    false,
                    Letter::Modified,
                    Some(Lines {
                        added: 3,
                        removed: 1
                    })
                ),
                (
                    "new.md",
                    true,
                    Letter::Renamed,
                    Some(Lines {
                        added: 1,
                        removed: 1
                    })
                ),
                ("logo.png", false, Letter::Added, None),
            ]
        );
    }

    #[test]
    fn only_the_checked_out_branchs_live_upstream_counts() {
        assert_eq!(
            upstream(b" \0refs/remotes/origin/x\0\n*\0refs/remotes/origin/main\0ahead 1\n"),
            Some("refs/remotes/origin/main".into())
        );
        assert_eq!(upstream(b"*\0refs/remotes/origin/main\0gone\n"), None);
        assert_eq!(upstream(b"*\0\0\n"), None);
    }
}
