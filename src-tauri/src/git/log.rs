use serde::{Deserialize, Serialize};
use specta::Type;
use std::collections::HashSet;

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
    fn only_the_checked_out_branchs_live_upstream_counts() {
        assert_eq!(
            upstream(b" \0refs/remotes/origin/x\0\n*\0refs/remotes/origin/main\0ahead 1\n"),
            Some("refs/remotes/origin/main".into())
        );
        assert_eq!(upstream(b"*\0refs/remotes/origin/main\0gone\n"), None);
        assert_eq!(upstream(b"*\0\0\n"), None);
    }
}
