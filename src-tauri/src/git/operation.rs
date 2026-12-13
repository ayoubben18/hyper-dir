use serde::{Deserialize, Serialize};
use specta::Type;
use std::{fs, path::Path};

/// An Operation in progress: git stopped part-way and waits for the user.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum Operation {
    Merging,
    /// At commit `step` of `total`; both 0 when git has not written them yet.
    Rebasing {
        step: u32,
        total: u32,
    },
    CherryPicking,
    Reverting,
}

/// Reads the Operation from a Worktree's own git dir. `rebase-apply` without `applying` is
/// a rebase; with it, it is `git am`, not an Operation shown.
pub fn read(git_dir: &Path) -> Option<Operation> {
    let merge = git_dir.join("rebase-merge");
    if merge.is_dir() {
        return Some(rebasing(&merge, "msgnum", "end"));
    }
    let apply = git_dir.join("rebase-apply");
    if apply.is_dir() && !apply.join("applying").exists() {
        return Some(rebasing(&apply, "next", "last"));
    }
    [
        ("MERGE_HEAD", Operation::Merging),
        ("CHERRY_PICK_HEAD", Operation::CherryPicking),
        ("REVERT_HEAD", Operation::Reverting),
    ]
    .into_iter()
    .find(|(file, _)| git_dir.join(file).is_file())
    .map(|(_, operation)| operation)
}

fn rebasing(dir: &Path, step: &str, total: &str) -> Operation {
    let number = |file| {
        fs::read_to_string(dir.join(file))
            .ok()
            .and_then(|text| text.trim().parse().ok())
            .unwrap_or(0)
    };
    Operation::Rebasing {
        step: number(step),
        total: number(total),
    }
}
