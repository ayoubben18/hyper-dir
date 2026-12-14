use std::{
    collections::{BTreeSet, HashSet},
    path::{Path, PathBuf},
    sync::Mutex,
};

use super::Followed;
use crate::git::{GitChange, Repository};

/// Leaves a Worktree's changed files git ignores out of its events, unless a Window follows
/// them. Remembers the folders git reported ignored (so holding no tracked file) and forgets
/// them whenever the ignore rules or the index may have moved: a `.gitignore` among the
/// files, `info/exclude`, or the Worktree's index or HEAD.
#[derive(Default)]
pub(super) struct IgnoreFilter {
    folders: HashSet<PathBuf>,
}

impl IgnoreFilter {
    /// The `files` (relative to `worktree`) worth an event. When git can't answer, every
    /// file is kept: a spurious change beats a lost one.
    pub fn filter(
        &mut self,
        followed: &Mutex<Followed>,
        repository: Option<&Repository>,
        worktree: &Path,
        files: Vec<PathBuf>,
    ) -> Vec<PathBuf> {
        if files.iter().any(|file| file.ends_with(".gitignore")) {
            self.folders.clear();
        }
        let mut kept = Vec::new();
        let mut unknown = Vec::new();
        {
            let followed = followed.lock().unwrap();
            for file in files {
                if followed.covers(worktree, &file) {
                    kept.push(file);
                } else if !file.ancestors().any(|folder| self.folders.contains(folder)) {
                    unknown.push(file);
                }
            }
        }
        let Some(repository) = repository.filter(|_| !unknown.is_empty()) else {
            kept.extend(unknown);
            return kept;
        };

        // Asking about each file's folders too lets a whole ignored folder be cached.
        let folders: BTreeSet<&Path> = unknown
            .iter()
            .flat_map(|file| file.ancestors().skip(1))
            .filter(|folder| !folder.as_os_str().is_empty())
            .collect();
        let query: Vec<PathBuf> = (folders.iter().map(|folder| folder.to_path_buf()))
            .chain(unknown.iter().cloned())
            .collect();
        match repository.ignored(worktree, &query) {
            Ok(ignored) => {
                let ignored: HashSet<PathBuf> = ignored.into_iter().collect();
                self.folders.extend(
                    (folders.into_iter())
                        .filter(|folder| ignored.contains(*folder))
                        .map(Path::to_path_buf),
                );
                kept.extend(unknown.into_iter().filter(|file| !ignored.contains(file)));
            }
            Err(_) => kept.extend(unknown),
        }
        kept
    }

    /// `change` moved git state in `worktree`'s repository.
    pub fn note(&mut self, worktree: &Path, change: &GitChange) {
        let moved = match change {
            GitChange::Excludes => true,
            // The index decides what is tracked, and a tracked file is never ignored.
            GitChange::Head(path) | GitChange::Worktree(path) => path == worktree,
            GitChange::Refs | GitChange::WorktreeList => false,
        };
        if moved {
            self.folders.clear();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::git::fixtures::{TempDir, git};
    use std::{collections::HashMap, fs};

    fn paths(paths: &[&str]) -> Vec<PathBuf> {
        paths.iter().map(PathBuf::from).collect()
    }

    #[test]
    fn ignored_files_are_left_out_unless_tracked_or_followed_by_a_window() {
        let temp = TempDir::new();
        let app = temp.0.join("app");
        fs::create_dir_all(app.join("dist")).unwrap();
        git(&app, &["init", "-q", "-b", "main"]);
        fs::write(app.join(".gitignore"), "dist/\n*.log\n").unwrap();
        fs::write(app.join("dist/keep.js"), "").unwrap();
        git(&app, &["add", "-f", "dist/keep.js"]);
        let repository = Repository::discover(&app).unwrap();
        let mut followed = Followed::default();
        followed.0.insert(
            "main".into(),
            HashMap::from([(app.clone(), paths(&["build.log"]))]),
        );
        let followed = Mutex::new(followed);

        let changed = paths(&[
            "src/a.rs",
            "dist/out.js",
            "dist/keep.js",
            "build.log",
            "x.log",
        ]);
        let kept = IgnoreFilter::default().filter(&followed, Some(&repository), &app, changed);

        assert_eq!(kept, paths(&["build.log", "src/a.rs", "dist/keep.js"]));
    }

    #[test]
    fn a_gitignore_edit_or_a_moved_index_brings_a_cached_folders_files_back() {
        let temp = TempDir::new();
        let app = temp.0.join("app");
        fs::create_dir_all(app.join("dist")).unwrap();
        git(&app, &["init", "-q", "-b", "main"]);
        fs::write(app.join(".gitignore"), "dist/\n").unwrap();
        let repository = Repository::discover(&app).unwrap();
        let followed = Mutex::new(Followed::default());
        let mut ignore = IgnoreFilter::default();
        let filter = |ignore: &mut IgnoreFilter, files: &[&str]| {
            ignore.filter(&followed, Some(&repository), &app, paths(files))
        };
        assert!(filter(&mut ignore, &["dist/a.js"]).is_empty());

        fs::write(app.join(".gitignore"), "").unwrap();
        assert!(filter(&mut ignore, &["dist/a.js"]).is_empty(), "cached");
        assert_eq!(
            filter(&mut ignore, &[".gitignore", "dist/a.js"]),
            paths(&[".gitignore", "dist/a.js"])
        );

        fs::write(app.join(".gitignore"), "dist/\n").unwrap();
        filter(&mut ignore, &[".gitignore", "dist/a.js"]);
        fs::write(app.join("dist/a.js"), "").unwrap();
        git(&app, &["add", "-f", "dist/a.js"]);
        let other = temp.0.join("app-feat");
        ignore.note(&app, &GitChange::Worktree(other));
        assert!(
            filter(&mut ignore, &["dist/a.js"]).is_empty(),
            "another index"
        );
        ignore.note(&app, &GitChange::Worktree(app.clone()));
        assert_eq!(filter(&mut ignore, &["dist/a.js"]), paths(&["dist/a.js"]));
    }
}
