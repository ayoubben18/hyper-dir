//! Worktree files: the only reader of a Worktree's files. Every path the UI sends is first
//! confined to a registered Worktree (`confine`); reads take the `Confined` it returns, never
//! a raw path. Each read runs off the main thread and carries a fresh `revision`.

mod confine;
mod file;
mod folder;

use std::path::PathBuf;
use tauri::AppHandle;
use tauri_plugin_opener::OpenerExt;

use crate::blocking::off_main;
use crate::error::{CoreError, CoreErrorKind, CoreResult};
use crate::revision;
#[cfg(test)]
pub(crate) use confine::confined_in;
pub use confine::{Confined, confine, listed, within};
pub use file::{FilesExist, Opened, ReadFile, line_count, open, read};
pub use folder::{Folder, ignored};

/// The entries of `folder` (relative to `worktree`; `""` is the Worktree itself).
#[tauri::command]
pub async fn folder_list(app: AppHandle, worktree: PathBuf, folder: PathBuf) -> CoreResult<Folder> {
    off_main(move || folder::list(&confine(&app, &worktree, &folder)?)).await
}

/// The file at `path` (relative to `worktree`). A file gone from disk is `missing`; a
/// Worktree gone from disk fails as `folderMissing`, one no longer in the Registry as
/// `notRegistered`.
#[tauri::command]
pub async fn file_read(app: AppHandle, worktree: PathBuf, path: PathBuf) -> CoreResult<ReadFile> {
    off_main(move || file::read(&confine(&app, &worktree, &path)?)).await
}

/// Whether each of `paths` (relative to `worktree`) is a file, in order: one call per
/// Markdown document's links. A path leaving the Worktree, a folder or nothing is `false`;
/// an unregistered or gone Worktree fails as for `file_read`.
#[tauri::command]
pub async fn files_exist(
    app: AppHandle,
    worktree: PathBuf,
    paths: Vec<PathBuf>,
) -> CoreResult<FilesExist> {
    off_main(move || {
        let revision = revision::next();
        let exist = (paths.iter())
            .map(|path| match confine(&app, &worktree, path) {
                Ok(confined) => Ok(file::exists(&confined)),
                Err(error) if matches!(error.kind, CoreErrorKind::OutsideWorktree) => Ok(false),
                Err(error) => Err(error),
            })
            .collect::<CoreResult<_>>()?;
        Ok(FilesExist { revision, exist })
    })
    .await
}

/// Shows the file at `path` (relative to `worktree`) selected in Finder.
#[tauri::command]
pub async fn file_reveal(app: AppHandle, worktree: PathBuf, path: PathBuf) -> CoreResult<()> {
    off_main(move || {
        let confined = confine(&app, &worktree, &path)?;
        app.opener()
            .reveal_item_in_dir(confined.path())
            .map_err(|error| CoreError::new(CoreErrorKind::Io, error.to_string()))
    })
    .await
}
