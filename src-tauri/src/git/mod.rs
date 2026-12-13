//! The Git seam: the only module that runs `git` (the CLI, per ADR-0001) or reads its
//! output. Every run is read-only (`GIT_OPTIONAL_LOCKS=0`), non-interactive and timed out.
//! Calls block on the process, so run them off the main thread.

#[cfg(test)]
pub mod fixtures;
mod layout;
mod log;
mod operation;
mod run;
mod status;
mod worktree;

use std::{
    collections::HashSet,
    ffi::OsStr,
    fs,
    os::unix::ffi::OsStrExt,
    path::{Path, PathBuf},
};

use crate::error::{CoreError, CoreErrorKind, CoreResult};
pub use layout::{GitChange, Layout};
pub use log::Commit;
pub use operation::Operation;
pub use status::{Letter, Lines, WorktreeStatus};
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

    /// The files of `worktree` (one of this repository's Worktrees) git knows of, relative to
    /// it, sorted, each once: tracked ones and untracked ones its ignore rules don't exclude.
    /// A tracked file may be gone from disk; a submodule is listed as its folder.
    pub fn files(&self, worktree: &Path) -> CoreResult<Vec<PathBuf>> {
        let output = run::git(
            worktree,
            &[
                "ls-files",
                "--cached",
                "--others",
                "--exclude-standard",
                "-z",
            ],
        )?;
        let mut files: Vec<PathBuf> = output
            .split(|byte| *byte == 0)
            .filter(|path| !path.is_empty())
            .map(|path| PathBuf::from(OsStr::from_bytes(path)))
            .collect();
        // An unmerged path is listed once per stage.
        files.sort();
        files.dedup();
        Ok(files)
    }

    /// The git status of `worktree` (one of this repository's Worktrees): its HEAD, Upstream
    /// and Changes with line counts per side. Every untracked file is listed (none counted);
    /// past `MAX_CHANGES` the list stops and `total` stays exact.
    pub fn status(&self, worktree: &Path) -> CoreResult<WorktreeStatus> {
        let output = run::git(
            worktree,
            &["status", "--porcelain=v2", "-z", "--branch", "-uall"],
        )?;
        let status::Parsed { mut status, born } = status::parse(&output);
        if status
            .changes
            .iter()
            .all(|change| change.staged.is_none() && change.unstaged.is_none())
        {
            return Ok(status);
        }
        let numstat = |against: &[&str]| -> CoreResult<status::Numstat> {
            let mut args = vec!["diff", "--numstat", "-z", "--no-ext-diff", "--no-textconv"];
            args.extend_from_slice(against);
            args.push("--");
            Ok(status::parse_numstat(&run::git(worktree, &args)?))
        };
        let staged_and_not = status
            .changes
            .iter()
            .any(|change| change.staged.is_some() && change.unstaged.is_some());
        let combined = if born && staged_and_not {
            numstat(&["HEAD"])?
        } else {
            status::Numstat::new()
        };
        status::count(
            &mut status,
            &numstat(&["--cached"])?,
            &numstat(&[])?,
            &combined,
        );
        Ok(status)
    }

    /// The Operation in progress in `worktree`, read from its own git dir (a linked
    /// Worktree's `<common>/worktrees/<name>`).
    pub fn operation(&self, worktree: &Path) -> CoreResult<Option<Operation>> {
        Ok(operation::read(&git_dir(worktree, "--git-dir")?))
    }

    /// The last `count` commits of `worktree`'s HEAD, newest first; empty on a branch with no
    /// commits yet. Marks the ones its Upstream lacks.
    pub fn log(&self, worktree: &Path, count: usize) -> CoreResult<Vec<Commit>> {
        let refs = run::git(
            worktree,
            &["for-each-ref", log::UPSTREAM_FORMAT, "refs/heads"],
        )?;
        let unpushed: HashSet<String> = match log::upstream(&refs) {
            Some(upstream) => String::from_utf8_lossy(&run::git(
                worktree,
                &[
                    "rev-list",
                    "--ignore-missing",
                    "HEAD",
                    "--not",
                    &upstream,
                    "--",
                ],
            )?)
            .lines()
            .map(str::to_string)
            .collect(),
            None => HashSet::new(),
        };
        let max_count = format!("--max-count={count}");
        let output = run::git(
            worktree,
            &[
                "log",
                &max_count,
                "-z",
                "--no-show-signature",
                log::FORMAT,
                "--ignore-missing",
                "HEAD",
                "--",
            ],
        )?;
        Ok(log::parse(&output, &unpushed))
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
    let canonical = fs::canonicalize(path).map_err(|error| CoreError::at_folder(error, path))?;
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
    use fixtures::{TempDir, git, git_fails};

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
    fn a_repositorys_fsmonitor_command_never_runs() {
        let temp = TempDir::new();
        let app = temp.0.join("app");
        fs::create_dir_all(&app).unwrap();
        git(&app, &["init", "-q", "-b", "main"]);
        git(&app, &["commit", "-q", "--allow-empty", "-m", "first"]);
        let ran = temp.0.join("ran");
        let hook = format!("touch '{}'; false", ran.display());
        git(&app, &["config", "core.fsmonitor", &hook]);

        let repository = Repository::discover(&app).unwrap();
        repository.ignored(&app, &[PathBuf::from("a")]).unwrap();
        repository.worktrees().unwrap();
        assert!(
            !ran.exists(),
            "git ran the repository's core.fsmonitor command"
        );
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
    fn status_counts_each_side_and_a_file_on_both_sides_against_head() {
        let temp = TempDir::new();
        let app = temp.0.join("app");
        fs::create_dir_all(&app).unwrap();
        git(&app, &["init", "-q", "-b", "main"]);
        fs::write(app.join("f.txt"), "a\nb\n").unwrap();
        fs::write(app.join("old.txt"), "x\n").unwrap();
        fs::write(app.join("bin"), b"\0\x01").unwrap();
        git(&app, &["add", "."]);
        git(&app, &["commit", "-q", "-m", "first"]);
        git(&app, &["mv", "old.txt", "new name.txt"]);
        fs::write(app.join("f.txt"), "a\nb\nc\n").unwrap();
        git(&app, &["add", "f.txt"]);
        fs::write(app.join("f.txt"), "a\nc\nd\n").unwrap();
        fs::write(app.join("bin"), b"\0\x02").unwrap();
        fs::write(app.join("un tracked.txt"), "u\n").unwrap();

        let status = Repository::discover(&app).unwrap().status(&app).unwrap();
        let lines = |added, removed| Some(status::Lines { added, removed });
        let change = |path: &str| {
            status
                .changes
                .iter()
                .find(|change| change.path == Path::new(path))
                .unwrap()
        };
        assert_eq!(status.total, 4);
        let both = change("f.txt");
        assert_eq!(both.staged.unwrap().lines, lines(1, 0));
        assert_eq!(both.unstaged.unwrap().lines, lines(1, 1));
        assert_eq!(both.lines, lines(2, 1));
        assert_eq!(change("bin").lines, None);
        let renamed = change("new name.txt");
        assert_eq!(renamed.letter, status::Letter::Renamed);
        assert_eq!(renamed.from.as_deref(), Some(Path::new("old.txt")));
        assert_eq!(change("un tracked.txt").letter, status::Letter::Untracked);
    }

    #[test]
    fn status_never_runs_a_filter_driver_from_the_repository_config() {
        let temp = TempDir::new();
        let app = temp.0.join("app");
        let ran = temp.0.join("filter ran");
        fs::create_dir_all(&app).unwrap();
        git(&app, &["init", "-q", "-b", "main"]);
        fs::write(app.join("f.txt"), "a\n").unwrap();
        git(&app, &["add", "."]);
        git(&app, &["commit", "-q", "-m", "first"]);
        fs::write(app.join("f.txt"), "a\nb\n").unwrap();
        git(&app, &["add", "f.txt"]);
        let clean = format!("touch '{}'; cat", ran.display());
        git(&app, &["config", "filter.x.clean", &clean]);
        git(&app, &["config", "filter.x.required", "true"]);
        fs::write(app.join(".gitattributes"), "* filter=x\n").unwrap();
        fs::write(app.join("f.txt"), "a\nb\nc\n").unwrap();

        let status = Repository::discover(&app).unwrap().status(&app).unwrap();
        assert!(!ran.exists(), "the repository's clean filter ran");
        let changed = (status.changes.iter())
            .find(|change| change.path == Path::new("f.txt"))
            .unwrap();
        assert_eq!(
            changed.lines,
            Some(status::Lines {
                added: 2,
                removed: 0
            })
        );
    }

    #[test]
    fn a_branch_with_no_commits_has_a_status_and_no_log() {
        let temp = TempDir::new();
        let app = temp.0.join("app");
        fs::create_dir_all(&app).unwrap();
        git(&app, &["init", "-q", "-b", "main"]);
        fs::write(app.join("f.txt"), "a\n").unwrap();
        git(&app, &["add", "f.txt"]);
        fs::write(app.join("f.txt"), "a\nb\n").unwrap();

        let repository = Repository::discover(&app).unwrap();
        let status = repository.status(&app).unwrap();
        assert_eq!(
            status.changes[0].staged.unwrap().letter,
            status::Letter::Added
        );
        assert!(repository.log(&app, 10).unwrap().is_empty());
        assert_eq!(repository.operation(&app).unwrap(), None);
    }

    #[test]
    fn a_linked_worktree_reads_its_upstream_unpushed_commits_and_its_own_operation() {
        let temp = TempDir::new();
        let app = temp.0.join("app");
        fs::create_dir_all(&app).unwrap();
        git(&app, &["init", "-q", "-b", "main"]);
        fs::write(app.join("f.txt"), "a\n").unwrap();
        git(&app, &["add", "."]);
        git(&app, &["commit", "-q", "-m", "first"]);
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
        git(&linked, &["branch", "-q", "-u", "main"]);
        fs::write(linked.join("f.txt"), "b\n").unwrap();
        git(&linked, &["commit", "-q", "-am", "feat: b"]);
        fs::write(app.join("f.txt"), "c\n").unwrap();
        git(&app, &["commit", "-q", "-am", "main: c"]);

        let repository = Repository::discover(&app).unwrap();
        let status = repository.status(&linked).unwrap();
        let upstream = status.upstream.unwrap();
        assert_eq!(
            (upstream.name.as_str(), upstream.ahead, upstream.behind),
            ("main", 1, 1)
        );
        let log = repository.log(&linked, 10).unwrap();
        let marks: Vec<_> = log
            .iter()
            .map(|c| (c.subject.as_str(), c.unpushed))
            .collect();
        assert_eq!(marks, [("feat: b", true), ("first", false)]);
        assert!(
            repository
                .log(&app, 10)
                .unwrap()
                .iter()
                .all(|c| !c.unpushed)
        );

        fs::write(app.join(".git/worktrees/app-feat/MERGE_HEAD"), "").unwrap();
        assert_eq!(
            repository.operation(&linked).unwrap(),
            Some(Operation::Merging)
        );
        assert_eq!(repository.operation(&app).unwrap(), None);
        fs::create_dir_all(app.join(".git/rebase-merge")).unwrap();
        fs::write(app.join(".git/rebase-merge/msgnum"), "2\n").unwrap();
        fs::write(app.join(".git/rebase-merge/end"), "5\n").unwrap();
        assert_eq!(
            repository.operation(&app).unwrap(),
            Some(Operation::Rebasing { step: 2, total: 5 })
        );
    }

    #[test]
    fn a_merge_conflict_is_a_u_change_while_the_worktree_is_merging() {
        let temp = TempDir::new();
        let app = temp.0.join("app");
        fs::create_dir_all(&app).unwrap();
        git(&app, &["init", "-q", "-b", "main"]);
        fs::write(app.join("f.txt"), "a\n").unwrap();
        git(&app, &["add", "."]);
        git(&app, &["commit", "-q", "-m", "first"]);
        git(&app, &["checkout", "-q", "-b", "feat"]);
        fs::write(app.join("f.txt"), "feat\n").unwrap();
        git(&app, &["commit", "-q", "-am", "feat"]);
        git(&app, &["checkout", "-q", "main"]);
        fs::write(app.join("f.txt"), "main\n").unwrap();
        git(&app, &["commit", "-q", "-am", "main"]);
        git_fails(&app, &["merge", "-q", "feat"]);

        let repository = Repository::discover(&app).unwrap();
        let status = repository.status(&app).unwrap();
        let letters: Vec<_> = (status.changes.iter())
            .map(|change| (change.path.to_str().unwrap(), change.letter))
            .collect();
        assert_eq!(letters, [("f.txt", status::Letter::Conflicted)]);
        assert_eq!(
            repository.operation(&app).unwrap(),
            Some(Operation::Merging)
        );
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
