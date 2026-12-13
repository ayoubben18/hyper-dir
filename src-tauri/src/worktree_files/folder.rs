use serde::Serialize;
use specta::Type;
use std::{fs, io, path::PathBuf};

use super::Confined;
use crate::error::{CoreError, CoreErrorKind, CoreResult};
use crate::git::Repository;
use crate::revision;

#[derive(Debug, Clone, Serialize, Type)]
pub struct Folder {
    /// From `revision::next()`: the UI drops a listing older than the one it holds.
    pub revision: u32,
    /// Folders first, then files, each by name ignoring case. `.git` is left out.
    pub entries: Vec<Entry>,
}

#[derive(Debug, Clone, Serialize, Type)]
pub struct Entry {
    pub name: String,
    pub kind: EntryKind,
    /// git's ignore rules exclude it. Unmarked when git can't answer.
    pub ignored: bool,
}

/// A symlink takes the kind of what it points to; a broken one is a file.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum EntryKind {
    Folder,
    File,
}

/// `folderMissing` when the folder is gone.
pub fn list(folder: &Confined) -> CoreResult<Folder> {
    // Taken before reading, so a listing that started later always carries a newer one.
    let revision = revision::next();
    let mut entries = Vec::new();
    for entry in fs::read_dir(folder.path()).map_err(|error| missing(error, folder))? {
        let entry = entry?;
        let name = entry.file_name();
        if name == ".git" {
            continue;
        }
        let is_folder = fs::metadata(entry.path()).is_ok_and(|m| m.is_dir());
        entries.push(Entry {
            name: name.to_string_lossy().into_owned(),
            kind: if is_folder {
                EntryKind::Folder
            } else {
                EntryKind::File
            },
            ignored: false,
        });
    }
    mark_ignored(folder, &mut entries);
    entries.sort_by_cached_key(|entry| (entry.kind, entry.name.to_lowercase(), entry.name.clone()));
    Ok(Folder { revision, entries })
}

fn mark_ignored(folder: &Confined, entries: &mut [Entry]) {
    if entries.is_empty() {
        return;
    }
    let paths: Vec<PathBuf> = entries
        .iter()
        .map(|entry| folder.relative().join(&entry.name))
        .collect();
    let Ok(ignored) = Repository::discover(folder.project())
        .and_then(|repository| repository.ignored(folder.worktree(), &paths))
    else {
        return;
    };
    for (entry, path) in entries.iter_mut().zip(&paths) {
        entry.ignored = ignored.contains(path);
    }
}

fn missing(error: io::Error, folder: &Confined) -> CoreError {
    match error.kind() {
        io::ErrorKind::NotFound => CoreError::new(
            CoreErrorKind::FolderMissing,
            format!("{} does not exist", folder.path().display()),
        ),
        _ => error.into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::git::fixtures::{TempDir, git};
    use crate::worktree_files::confine::confined_in;

    #[test]
    fn a_listing_puts_folders_first_by_name_ignoring_case_leaves_out_git_and_marks_ignored() {
        let temp = TempDir::new();
        let app = temp.0.join("app");
        for folder in ["Zeta", "alpha", "dist"] {
            fs::create_dir_all(app.join(folder)).unwrap();
        }
        git(&app, &["init", "-q", "-b", "main"]);
        fs::write(app.join(".gitignore"), "dist/\nnotes.log\n").unwrap();
        for file in ["b.txt", "A.md", "notes.log"] {
            fs::write(app.join(file), "").unwrap();
        }

        let listed = list(&confined_in(&app, "")).unwrap();

        let entries: Vec<_> = (listed.entries.iter())
            .map(|e| (e.name.as_str(), e.kind, e.ignored))
            .collect();
        use EntryKind::{File, Folder};
        assert_eq!(
            entries,
            [
                ("alpha", Folder, false),
                ("dist", Folder, true),
                ("Zeta", Folder, false),
                (".gitignore", File, false),
                ("A.md", File, false),
                ("b.txt", File, false),
                ("notes.log", File, true),
            ]
        );
    }
}
