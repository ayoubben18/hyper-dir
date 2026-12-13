use std::{
    ffi::OsString,
    fs, io,
    path::{Component, Path, PathBuf},
};
use tauri::{AppHandle, Manager};

use crate::error::{CoreError, CoreErrorKind, CoreResult};
use crate::registry::{Registry, RegistryState};

/// A path proven to lie inside a registered Worktree. Only `confine` makes one.
#[derive(Debug, Clone)]
pub struct Confined {
    project: PathBuf,
    worktree: PathBuf,
    relative: PathBuf,
    path: PathBuf,
}

impl Confined {
    /// The Project's Main worktree, as the Registry lists it.
    pub fn project(&self) -> &Path {
        &self.project
    }

    /// As the Registry lists it.
    pub fn worktree(&self) -> &Path {
        &self.worktree
    }

    /// Relative to the Worktree, symlinks resolved; empty for the Worktree itself.
    pub fn relative(&self) -> &Path {
        &self.relative
    }

    /// Canonical and absolute.
    pub fn path(&self) -> &Path {
        &self.path
    }
}

/// Confines `path` (relative to `worktree`; empty for the Worktree itself) to `worktree`,
/// which must be a Worktree of a registered Project, else `notRegistered`. `..`, an absolute
/// path, a symlink resolving outside and anything under `.git` fail as `outsideWorktree`. The
/// path need not exist: a missing tail is kept as given below its nearest existing folder.
/// `folderMissing` when the Worktree itself is gone.
pub fn confine(app: &AppHandle, worktree: &Path, path: &Path) -> CoreResult<Confined> {
    within(&app.state::<RegistryState>().current(), worktree, path)
}

fn within(registry: &Registry, worktree: &Path, path: &Path) -> CoreResult<Confined> {
    let project = registry.owner_of(worktree).ok_or_else(|| {
        CoreError::new(
            CoreErrorKind::NotRegistered,
            format!(
                "{} is not a Worktree of a registered Project",
                worktree.display()
            ),
        )
    })?;
    let outside = || {
        CoreError::new(
            CoreErrorKind::OutsideWorktree,
            format!("{} is outside {}", path.display(), worktree.display()),
        )
    };
    if !path.components().all(|c| matches!(c, Component::Normal(_))) {
        return Err(outside());
    }
    let root = fs::canonicalize(worktree).map_err(|error| match error.kind() {
        io::ErrorKind::NotFound => CoreError::new(
            CoreErrorKind::FolderMissing,
            format!("{} does not exist", worktree.display()),
        ),
        _ => error.into(),
    })?;
    let canonical = canonical(&root.join(path))?;
    let relative = canonical.strip_prefix(&root).map_err(|_| outside())?;
    if relative.components().any(|c| c.as_os_str() == ".git") {
        return Err(outside());
    }
    Ok(Confined {
        project: project.path.clone(),
        worktree: worktree.to_owned(),
        relative: relative.to_owned(),
        path: canonical,
    })
}

/// Resolves the nearest existing ancestor, so a symlinked parent of a missing file still
/// counts.
fn canonical(path: &Path) -> io::Result<PathBuf> {
    let mut missing: Vec<OsString> = Vec::new();
    let mut existing = path;
    loop {
        match fs::canonicalize(existing) {
            Ok(found) => return Ok(missing.iter().rev().fold(found, |p, name| p.join(name))),
            Err(error) if error.kind() == io::ErrorKind::NotFound => {
                let (Some(name), Some(parent)) = (existing.file_name(), existing.parent()) else {
                    return Err(error);
                };
                missing.push(name.to_owned());
                existing = parent;
            }
            Err(error) => return Err(error),
        }
    }
}
