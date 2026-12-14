use serde::Serialize;
use specta::Type;
use std::{
    fs,
    path::{Path, PathBuf},
};

use super::project::Refreshed;
use crate::error::{CoreError, CoreErrorKind, CoreResult};
use crate::git::{Repository, Worktree};

/// Set when the chosen folder is not the Main worktree it resolved to.
#[derive(Debug, Clone, Serialize, Type)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum ResolvedFrom {
    LinkedWorktree { folder: PathBuf },
    Subfolder { folder: PathBuf },
}

/// What git reports for a chosen folder.
pub struct Discovered {
    pub main_worktree: PathBuf,
    pub worktrees: Vec<Worktree>,
    /// The Worktree the folder is in: the deepest, when one is nested in another.
    pub worktree: PathBuf,
    pub resolved_from: Option<ResolvedFrom>,
}

/// A path the user typed or picked: surrounding spaces and trailing slashes trimmed, a
/// leading `~` expanded. A relative path is refused, since nothing says what it is
/// relative to.
pub fn typed_folder(typed: &str, home: &Path) -> CoreResult<PathBuf> {
    let typed = typed.trim();
    let trimmed = typed.trim_end_matches('/');
    let path = match trimmed {
        "" if typed.starts_with('/') => PathBuf::from("/"),
        "~" => home.to_path_buf(),
        _ => match trimmed.strip_prefix("~/") {
            Some(rest) => home.join(rest),
            None => PathBuf::from(trimmed),
        },
    };
    if !path.is_absolute() {
        return Err(CoreError::new(
            CoreErrorKind::FolderMissing,
            format!("Type the folder's full path, starting with / or ~ (not \"{typed}\")"),
        ));
    }
    Ok(path)
}

/// Blocks on git.
pub fn discover(folder: &Path) -> CoreResult<Discovered> {
    let repository = Repository::discover(folder)?;
    let worktrees = repository.worktrees()?;
    let main_worktree = repository.main_worktree().to_path_buf();
    let chosen = fs::canonicalize(folder)?;
    let worktree = (worktrees.iter())
        .map(|worktree| &worktree.path)
        .filter(|path| chosen.starts_with(path))
        .max_by_key(|path| path.components().count())
        .cloned()
        .unwrap_or_else(|| main_worktree.clone());
    let resolved_from = (chosen != main_worktree).then(|| {
        if chosen == worktree {
            ResolvedFrom::LinkedWorktree { folder: chosen }
        } else {
            ResolvedFrom::Subfolder { folder: chosen }
        }
    });
    Ok(Discovered {
        main_worktree,
        worktrees,
        worktree,
        resolved_from,
    })
}

/// Blocks on git. `None` when git failed for another reason than the folder being gone.
pub fn refresh(project: &Path) -> Option<Refreshed> {
    match Repository::discover(project).and_then(|repository| repository.worktrees()) {
        Ok(worktrees) => Some(Refreshed::Worktrees(worktrees)),
        Err(error) if matches!(error.kind, CoreErrorKind::FolderMissing) => {
            Some(Refreshed::Missing)
        }
        Err(_) => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_typed_path_has_its_tilde_expanded_and_trailing_slashes_trimmed() {
        let home = Path::new("/Users/me");
        let typed = |text| typed_folder(text, home).map_err(|e| e.message);

        assert_eq!(
            typed(" ~/code/app// "),
            Ok(PathBuf::from("/Users/me/code/app"))
        );
        assert_eq!(typed("~"), Ok(PathBuf::from("/Users/me")));
        assert_eq!(typed("/srv/app/"), Ok(PathBuf::from("/srv/app")));
        assert_eq!(typed("/"), Ok(PathBuf::from("/")));
        assert!(typed("code/app").is_err());
        assert!(typed("").is_err());
    }

    #[test]
    fn a_refresh_reports_a_gone_folder_as_missing_and_any_other_failure_as_no_answer() {
        let temp = std::env::temp_dir().join(format!("hyper-dir-refresh-{}", std::process::id()));
        let plain = temp.join("plain");
        fs::create_dir_all(&plain).unwrap();

        let gone = refresh(&temp.join("gone"));
        let not_a_repository = refresh(&plain);
        fs::remove_dir_all(&temp).unwrap();

        assert!(matches!(gone, Some(Refreshed::Missing)));
        assert!(not_a_repository.is_none());
    }
}
