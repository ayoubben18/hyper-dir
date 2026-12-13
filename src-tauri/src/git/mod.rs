//! The Git seam: the only module that runs `git` (the CLI, per ADR-0001) or reads its
//! output. Every run is read-only (`GIT_OPTIONAL_LOCKS=0`), non-interactive and timed out.
//! Calls block on the process, so run them off the main thread.

mod layout;
mod run;
mod worktree;

use std::{
    ffi::OsStr,
    fs, io,
    os::unix::ffi::OsStrExt,
    path::{Path, PathBuf},
};

use crate::error::{CoreError, CoreErrorKind, CoreResult};
pub use layout::{GitChange, Layout};
pub use worktree::Worktree;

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

    /// Where git keeps the repository's state, to tell what a change under a git dir means.
    /// Runs git once per Worktree; a linked Worktree git can't answer for is left out.
    pub fn layout(&self) -> CoreResult<Layout> {
        let mut layout = Layout {
            common: git_dir(&self.main_worktree, "--git-common-dir")?,
            main_worktree: self.main_worktree.clone(),
            linked: Vec::new(),
        };
        for worktree in self.worktrees()? {
            if worktree.main {
                layout.main_worktree = worktree.path;
            } else if let Ok(path) = git_dir(&worktree.path, "--git-dir") {
                layout.linked.push(layout::LinkedGitDir {
                    worktree: worktree.path,
                    path,
                });
            }
        }
        Ok(layout)
    }

    /// Which of `paths` (relative to `worktree`, one of this repository's Worktrees) git's
    /// ignore rules exclude: nested `.gitignore`s, `info/exclude`, `core.excludesFile`.
    /// Everything under an ignored folder is ignored too. A tracked file is never ignored,
    /// nor is a folder holding one.
    pub fn ignored(&self, worktree: &Path, paths: &[PathBuf]) -> CoreResult<Vec<PathBuf>> {
        let mut input = Vec::new();
        for path in paths {
            input.extend_from_slice(path.as_os_str().as_bytes());
            input.push(0);
        }
        let output = run::query(worktree, &["check-ignore", "--stdin", "-z"], input)?;
        Ok(output
            .split(|byte| *byte == 0)
            .filter(|path| !path.is_empty())
            .map(|path| PathBuf::from(OsStr::from_bytes(path)))
            .collect())
    }
}

/// `git rev-parse <which>` in `folder`, as a canonical path.
fn git_dir(folder: &Path, which: &str) -> CoreResult<PathBuf> {
    let output = run::git(folder, &["rev-parse", "--path-format=absolute", which])?;
    canonical_folder(Path::new(String::from_utf8_lossy(&output).trim()))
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

#[cfg(test)]
mod tests {
    use super::*;
    use std::process::Command;
    use std::sync::atomic::{AtomicU32, Ordering};

    /// A fresh folder under the system temp folder, removed when dropped.
    struct TempDir(PathBuf);

    impl TempDir {
        fn new() -> Self {
            static NEXT: AtomicU32 = AtomicU32::new(0);
            let name = format!(
                "hyper-dir-git-{}-{}",
                std::process::id(),
                NEXT.fetch_add(1, Ordering::Relaxed)
            );
            let path = std::env::temp_dir().join(name);
            fs::create_dir_all(&path).unwrap();
            Self(fs::canonicalize(path).unwrap())
        }
    }

    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    /// Sets up fixtures with git, isolated from the machine's git configuration.
    fn git(folder: &Path, args: &[&str]) {
        let output = Command::new("git")
            .arg("-C")
            .arg(folder)
            .args(args)
            .env("GIT_CONFIG_GLOBAL", "/dev/null")
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .env("GIT_AUTHOR_NAME", "Test")
            .env("GIT_AUTHOR_EMAIL", "test@example.invalid")
            .env("GIT_COMMITTER_NAME", "Test")
            .env("GIT_COMMITTER_EMAIL", "test@example.invalid")
            .output()
            .unwrap();
        assert!(output.status.success(), "git {args:?}: {output:?}");
    }

    fn kind_of(result: CoreResult<Repository>) -> CoreErrorKind {
        match result {
            Ok(repository) => panic!("resolved to {}", repository.main_worktree().display()),
            Err(error) => error.kind,
        }
    }

    #[test]
    fn a_subfolder_or_linked_worktree_resolves_to_the_main_worktree_listed_first() {
        let temp = TempDir::new();
        let app = temp.0.join("app");
        fs::create_dir_all(app.join("src/deep")).unwrap();
        git(&app, &["init", "-q", "-b", "main"]);
        git(&app, &["commit", "-q", "--allow-empty", "-m", "first"]);
        let linked = temp.0.join("app-feat");
        git(
            &app,
            &[
                "worktree",
                "add",
                "-q",
                "-b",
                "feat",
                linked.to_str().unwrap(),
            ],
        );

        for folder in [&app, &app.join("src/deep"), &linked] {
            let repository = Repository::discover(folder).unwrap();
            assert_eq!(repository.main_worktree(), app, "from {}", folder.display());
        }

        let worktrees = Repository::discover(&linked).unwrap().worktrees().unwrap();
        let listed: Vec<_> = worktrees.iter().map(|w| (w.path.clone(), w.main)).collect();
        assert_eq!(listed, [(app.clone(), true), (linked, false)]);
    }

    #[test]
    fn ignored_paths_follow_gits_rules_and_a_tracked_file_or_its_folder_is_never_ignored() {
        let temp = TempDir::new();
        let app = temp.0.join("app");
        fs::create_dir_all(app.join("dist/sub")).unwrap();
        git(&app, &["init", "-q", "-b", "main"]);
        fs::write(app.join(".gitignore"), "dist/\n").unwrap();
        fs::write(app.join("dist/keep.js"), "").unwrap();
        git(&app, &["add", "-f", "dist/keep.js"]);

        let repository = Repository::discover(&app).unwrap();
        let paths: Vec<PathBuf> = ["dist", "dist/keep.js", "dist/sub", "dist/sub/a.js", "src/a"]
            .into_iter()
            .map(PathBuf::from)
            .collect();
        let ignored = repository.ignored(&app, &paths).unwrap();
        assert_eq!(ignored, [PathBuf::from("dist/sub"), "dist/sub/a.js".into()]);
        assert!(repository.ignored(&app, &paths[4..]).unwrap().is_empty());
    }

    #[test]
    fn a_layout_tells_a_linked_worktrees_head_from_shared_refs() {
        let temp = TempDir::new();
        let app = temp.0.join("app");
        fs::create_dir_all(&app).unwrap();
        git(&app, &["init", "-q", "-b", "main"]);
        git(&app, &["commit", "-q", "--allow-empty", "-m", "first"]);
        let linked = temp.0.join("app-feat");
        git(
            &app,
            &[
                "worktree",
                "add",
                "-q",
                "-b",
                "feat",
                linked.to_str().unwrap(),
            ],
        );

        let layout = Repository::discover(&app).unwrap().layout().unwrap();
        assert_eq!(layout.common(), app.join(".git"));
        assert_eq!(
            layout.classify(&app.join(".git/worktrees/app-feat/HEAD")),
            Some(GitChange::Head(linked))
        );
        assert_eq!(
            layout.classify(&app.join(".git/HEAD")),
            Some(GitChange::Head(app.clone()))
        );
        assert!(!layout.contains(&app.join("src")));
    }

    #[test]
    fn a_missing_folder_a_plain_folder_and_a_bare_repository_are_refused_by_kind() {
        let temp = TempDir::new();
        let plain = temp.0.join("plain");
        fs::create_dir_all(&plain).unwrap();
        let bare = temp.0.join("bare.git");
        fs::create_dir_all(&bare).unwrap();
        git(&bare, &["init", "-q", "--bare"]);

        assert!(matches!(
            kind_of(Repository::discover(&temp.0.join("gone"))),
            CoreErrorKind::FolderMissing
        ));
        assert!(matches!(
            kind_of(Repository::discover(&plain)),
            CoreErrorKind::NotARepository
        ));
        assert!(matches!(
            kind_of(Repository::discover(&bare)),
            CoreErrorKind::BareRepository
        ));
    }
}
