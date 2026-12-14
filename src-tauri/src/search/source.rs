use std::{
    fs,
    io::{self, Read},
    path::{Path, PathBuf},
};
use tauri::AppHandle;

use crate::worktree_files::{self, Confined, Opened};

/// Where a scan finds files: what git lists in a Worktree, and a way to read each.
pub trait Source: Sync {
    type File: Send + Sync;
    type Reader: std::io::Read;

    /// The Worktree's files, or why it could not be listed.
    fn list(&self, worktree: &Path) -> Result<Vec<Listed<Self::File>>, String>;
    /// `None` for a file that is gone, too large (over 10 MB) or unreadable: it is skipped.
    fn open(&self, file: &Self::File) -> Option<Self::Reader>;
}

pub struct Listed<F> {
    /// Relative to the Worktree.
    pub path: PathBuf,
    pub file: F,
}

/// The app's source: git's file list, confined and read through Worktree files.
pub struct WorktreeFiles(pub AppHandle);

impl Source for WorktreeFiles {
    type File = Confined;
    type Reader = io::Take<fs::File>;

    fn list(&self, worktree: &Path) -> Result<Vec<Listed<Confined>>, String> {
        let listed = worktree_files::listed(&self.0, worktree).map_err(|error| error.message)?;
        Ok((listed.into_iter())
            .map(|file| Listed {
                path: file.relative().to_owned(),
                file,
            })
            .collect())
    }

    fn open(&self, file: &Confined) -> Option<Self::Reader> {
        match worktree_files::open(file) {
            // A file that grew since it was measured is read only that far.
            Opened::File { file, size } => Some(file.take(size)),
            Opened::TooLarge | Opened::Missing | Opened::Unreadable => None,
        }
    }
}

#[cfg(test)]
type MemFiles = Vec<(PathBuf, Vec<u8>)>;

/// Worktrees in memory, for tests: by Worktree path, its files' relative paths and bytes; a
/// Worktree it lacks fails to list.
#[cfg(test)]
#[derive(Default)]
pub struct MemSource {
    pub worktrees: std::collections::BTreeMap<PathBuf, MemFiles>,
}

#[cfg(test)]
impl MemSource {
    pub fn with(mut self, worktree: &str, files: &[(&str, &str)]) -> Self {
        let files = (files.iter())
            .map(|(path, text)| (PathBuf::from(path), text.as_bytes().to_vec()))
            .collect();
        self.worktrees.insert(worktree.into(), files);
        self
    }
}

#[cfg(test)]
impl Source for MemSource {
    type File = Vec<u8>;
    type Reader = std::io::Cursor<Vec<u8>>;

    fn list(&self, worktree: &Path) -> Result<Vec<Listed<Vec<u8>>>, String> {
        let files = self
            .worktrees
            .get(worktree)
            .ok_or("not a Worktree")?
            .clone();
        Ok((files.into_iter())
            .map(|(path, file)| Listed { path, file })
            .collect())
    }

    fn open(&self, file: &Vec<u8>) -> Option<Self::Reader> {
        Some(std::io::Cursor::new(file.clone()))
    }
}
