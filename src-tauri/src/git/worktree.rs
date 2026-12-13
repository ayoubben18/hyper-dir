use serde::{Deserialize, Serialize};
use specta::Type;
use std::path::PathBuf;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
pub struct Worktree {
    pub path: PathBuf,
    pub head: Head,
    pub locked: bool,
    /// The Main worktree: the repository's own folder, not a linked one.
    pub main: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum Head {
    /// The short name, `main` rather than `refs/heads/main`.
    Branch {
        name: String,
    },
    Detached {
        sha: String,
    },
}

/// Parses `git worktree list --porcelain -z`: NUL-terminated fields, an empty field between
/// records, the Main worktree first. A bare repository's own entry and prunable entries are
/// left out, so a bare repository yields no worktree marked `main`.
pub fn parse(output: &[u8]) -> Vec<Worktree> {
    String::from_utf8_lossy(output)
        .split("\0\0")
        .filter(|record| !record.is_empty())
        .enumerate()
        .filter_map(|(index, record)| worktree(record, index == 0))
        .collect()
}

fn worktree(record: &str, main: bool) -> Option<Worktree> {
    let mut path = None;
    let mut sha = "";
    let mut branch = None;
    let mut locked = false;
    for field in record.split('\0') {
        let (key, value) = field.split_once(' ').unwrap_or((field, ""));
        match key {
            "worktree" => path = Some(PathBuf::from(value)),
            "HEAD" => sha = value,
            "branch" => branch = Some(value.strip_prefix("refs/heads/").unwrap_or(value)),
            "locked" => locked = true,
            "bare" | "prunable" => return None,
            _ => {}
        }
    }
    let head = match branch {
        Some(name) => Head::Branch { name: name.into() },
        None => Head::Detached { sha: sha.into() },
    };
    Some(Worktree {
        path: path?,
        head,
        locked,
        main,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_branches_detached_heads_and_locks_and_leaves_out_prunable_entries() {
        let output = b"worktree /src/app\0HEAD 1111\0branch refs/heads/main\0\0\
            worktree /src/wt-detached\0HEAD 2222\0detached\0locked on usb\0\0\
            worktree /src/wt-gone\0HEAD 3333\0branch refs/heads/gone\0prunable gitdir file points to non-existent location\0\0\
            worktree /src/wt-feat\0HEAD 4444\0branch refs/heads/feat/x\0locked\0\0";

        assert_eq!(
            parse(output),
            vec![
                Worktree {
                    path: "/src/app".into(),
                    head: Head::Branch {
                        name: "main".into()
                    },
                    locked: false,
                    main: true,
                },
                Worktree {
                    path: "/src/wt-detached".into(),
                    head: Head::Detached { sha: "2222".into() },
                    locked: true,
                    main: false,
                },
                Worktree {
                    path: "/src/wt-feat".into(),
                    head: Head::Branch {
                        name: "feat/x".into()
                    },
                    locked: true,
                    main: false,
                },
            ]
        );
    }

    #[test]
    fn a_bare_repository_has_no_main_worktree() {
        let output = b"worktree /src/app.git\0bare\0\0\
            worktree /src/wt\0HEAD 1111\0branch refs/heads/main\0\0";

        assert!(parse(output).iter().all(|worktree| !worktree.main));
    }
}
