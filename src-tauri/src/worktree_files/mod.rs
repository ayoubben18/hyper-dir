//! Worktree files: the only reader of a Worktree's files. Every path the UI sends is first
//! confined to a registered Worktree (`confine`); reads take the `Confined` it returns, never
//! a raw path. Each read runs off the main thread and carries a fresh `revision`.

mod confine;
mod folder;

use std::path::PathBuf;
use tauri::AppHandle;

use crate::blocking::off_main;
use crate::error::CoreResult;
pub use confine::{Confined, confine};
pub use folder::Folder;

/// The entries of `folder` (relative to `worktree`; `""` is the Worktree itself).
#[tauri::command]
pub async fn folder_list(app: AppHandle, worktree: PathBuf, folder: PathBuf) -> CoreResult<Folder> {
    off_main(move || folder::list(&confine(&app, &worktree, &folder)?)).await
}
