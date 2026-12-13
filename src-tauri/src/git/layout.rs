use std::path::{Path, PathBuf};

/// Where git keeps a repository's state on disk. Every path is canonical, as a file watcher
/// reports it.
#[derive(Debug, Clone)]
pub struct Layout {
    /// Shared by every Worktree: refs, objects, `worktrees/`; also the Main worktree's own
    /// git dir.
    pub(super) common: PathBuf,
    /// As `worktrees()` reports it.
    pub(super) main_worktree: PathBuf,
    pub(super) linked: Vec<LinkedGitDir>,
}

/// A linked Worktree's own git dir, `<common>/worktrees/<name>`.
#[derive(Debug, Clone)]
pub(super) struct LinkedGitDir {
    /// As `worktrees()` reports it.
    pub worktree: PathBuf,
    pub path: PathBuf,
}

/// What a change to one path under a git dir means.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GitChange {
    /// One Worktree's index or in-progress operation (merge, rebase, cherry-pick) moved.
    Worktree(PathBuf),
    /// One Worktree's HEAD moved: its git state, and the branch `worktrees()` reports.
    Head(PathBuf),
    /// Shared refs moved: every Worktree's git state.
    Refs,
    /// A Worktree may have been added, removed, locked or unlocked.
    WorktreeList,
    /// `info/exclude` changed: ignore rules moved for every Worktree.
    Excludes,
}

/// A Worktree's own state, kept in its own git dir.
const WORKTREE_STATE: [&str; 7] = [
    "index",
    "MERGE_HEAD",
    "REBASE_HEAD",
    "CHERRY_PICK_HEAD",
    "REVERT_HEAD",
    "rebase-merge",
    "rebase-apply",
];

impl Layout {
    /// The common git dir; the Main worktree's recursive watch covers it only when it sits
    /// inside the Main worktree.
    pub fn common(&self) -> &Path {
        &self.common
    }

    /// Whether `path` is under one of the repository's git dirs.
    pub fn contains(&self, path: &Path) -> bool {
        path.starts_with(&self.common) || self.linked.iter().any(|dir| path.starts_with(&dir.path))
    }

    /// What a change to `path` means; `None` for a path git's state does not hang on
    /// (`objects/`, `logs/`, lock files) or one outside every git dir.
    pub fn classify(&self, path: &Path) -> Option<GitChange> {
        if let Some(dir) = self.linked.iter().find(|dir| path.starts_with(&dir.path)) {
            let relative = path.strip_prefix(&dir.path).ok()?;
            return match first_name(relative) {
                None | Some("locked" | "gitdir") => Some(GitChange::WorktreeList),
                Some("HEAD") => Some(GitChange::Head(dir.worktree.clone())),
                Some(name) if name == "refs" || WORKTREE_STATE.contains(&name) => {
                    Some(GitChange::Worktree(dir.worktree.clone()))
                }
                Some(_) => None,
            };
        }
        let relative = path.strip_prefix(&self.common).ok()?;
        match first_name(relative)? {
            "HEAD" => Some(GitChange::Head(self.main_worktree.clone())),
            name if WORKTREE_STATE.contains(&name) => {
                Some(GitChange::Worktree(self.main_worktree.clone()))
            }
            "refs" | "packed-refs" => Some(GitChange::Refs),
            "worktrees" => Some(GitChange::WorktreeList),
            "info" if relative == Path::new("info/exclude") => Some(GitChange::Excludes),
            _ => None,
        }
    }
}

fn first_name(relative: &Path) -> Option<&str> {
    relative.components().next()?.as_os_str().to_str()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn layout() -> Layout {
        Layout {
            common: "/code/app/.git".into(),
            main_worktree: "/code/app".into(),
            linked: vec![LinkedGitDir {
                worktree: "/code/app-feat".into(),
                path: "/code/app/.git/worktrees/app-feat".into(),
            }],
        }
    }

    #[test]
    fn per_worktree_files_flag_their_worktree_and_shared_refs_flag_every_worktree() {
        let classify = |path: &str| layout().classify(Path::new(path));
        let main = || PathBuf::from("/code/app");
        let feat = || PathBuf::from("/code/app-feat");

        assert_eq!(
            classify("/code/app/.git/HEAD"),
            Some(GitChange::Head(main()))
        );
        assert_eq!(
            classify("/code/app/.git/index"),
            Some(GitChange::Worktree(main()))
        );
        assert_eq!(
            classify("/code/app/.git/rebase-merge/done"),
            Some(GitChange::Worktree(main()))
        );
        assert_eq!(
            classify("/code/app/.git/worktrees/app-feat/HEAD"),
            Some(GitChange::Head(feat()))
        );
        assert_eq!(
            classify("/code/app/.git/worktrees/app-feat/MERGE_HEAD"),
            Some(GitChange::Worktree(feat()))
        );
        assert_eq!(
            classify("/code/app/.git/refs/heads/main"),
            Some(GitChange::Refs)
        );
        assert_eq!(
            classify("/code/app/.git/packed-refs"),
            Some(GitChange::Refs)
        );
        assert_eq!(
            classify("/code/app/.git/info/exclude"),
            Some(GitChange::Excludes)
        );
    }

    #[test]
    fn worktree_list_changes_are_told_apart_and_objects_logs_and_locks_are_ignored() {
        let classify = |path: &str| layout().classify(Path::new(path));

        for path in [
            "/code/app/.git/worktrees/app-new/HEAD",
            "/code/app/.git/worktrees/app-feat",
            "/code/app/.git/worktrees/app-feat/locked",
        ] {
            assert_eq!(classify(path), Some(GitChange::WorktreeList), "{path}");
        }
        for path in [
            "/code/app/.git/objects/ab/cdef",
            "/code/app/.git/logs/HEAD",
            "/code/app/.git/index.lock",
            "/code/app/.git/worktrees/app-feat/logs/HEAD",
            "/code/app/src/main.rs",
        ] {
            assert_eq!(classify(path), None, "{path}");
        }
    }
}
