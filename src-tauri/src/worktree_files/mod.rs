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
pub use confine::{Confined, confine};
pub use file::ReadFile;
pub use folder::Folder;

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
