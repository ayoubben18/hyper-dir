//! The Git seam: the only module that runs `git` (the CLI, per ADR-0001) or reads its
//! output. Every run is read-only (`GIT_OPTIONAL_LOCKS=0`), non-interactive and timed out.
//! Calls block on the process, so run them off the main thread.

mod run;
mod worktree;

use std::{
    fs, io,
    path::{Path, PathBuf},
};

use crate::error::{CoreError, CoreErrorKind, CoreResult};
pub use worktree::{Head, Worktree};

/// A non-bare repository, held by its Main worktree.
pub struct Repository {
    main_worktree: PathBuf,
}

impl Repository {
    /// Resolves any folder inside a repository (the Main worktree, a subfolder, a linked
    /// worktree, its `.git` folder) to the repository's Main worktree. Fails with
    /// `folderMissing`, `notARepository` (also for a file), `bareRepository` (also for a
    /// linked worktree of a bare repository), `gitMissing` or `gitFailed`.
    pub fn discover(path: &Path) -> CoreResult<Self> {
        let main = list(path)?
            .into_iter()
            .find(|worktree| worktree.main)
            .ok_or_else(|| {
                CoreError::new(
                    CoreErrorKind::BareRepository,
                    format!("{} is in a bare repository", path.display()),
                )
            })?;
        Ok(Self {
            main_worktree: canonical_folder(&main.path)?,
        })
    }

    /// Canonical, so it can be compared with a canonicalized input to tell whether
    /// `discover` resolved away from the folder it was given.
    pub fn main_worktree(&self) -> &Path {
        &self.main_worktree
    }

    /// The Main worktree first, then linked ones in git's order. `folderMissing` once the
    /// Main worktree's folder is gone.
    pub fn worktrees(&self) -> CoreResult<Vec<Worktree>> {
        list(&self.main_worktree)
    }
}

fn list(folder: &Path) -> CoreResult<Vec<Worktree>> {
    let folder = canonical_folder(folder)?;
    let output = run::git(&folder, &["worktree", "list", "--porcelain", "-z"])?;
    Ok(worktree::parse(&output))
}

fn canonical_folder(path: &Path) -> CoreResult<PathBuf> {
    let canonical = fs::canonicalize(path).map_err(|error| match error.kind() {
        io::ErrorKind::NotFound => CoreError::new(
            CoreErrorKind::FolderMissing,
            format!("{} does not exist", path.display()),
        ),
        _ => error.into(),
    })?;
    if !canonical.is_dir() {
        return Err(CoreError::new(
            CoreErrorKind::NotARepository,
            format!("{} is not a folder", path.display()),
        ));
    }
    Ok(canonical)
}
