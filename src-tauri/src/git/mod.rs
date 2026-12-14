//! The Git seam: the only module that runs `git` (the CLI, per ADR-0001) or reads its
//! output. Every run is read-only (`GIT_OPTIONAL_LOCKS=0`), non-interactive and timed out.
//! Calls block on the process, so run them off the main thread.

mod diff;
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

use crate::content;
use crate::error::{CoreError, CoreErrorKind, CoreResult};
pub use diff::{Against, Blob, Diff, Hunk, ModeChange, Rev};
pub use layout::{GitChange, Layout};
pub use log::{Commit, CommitDetails};
pub use operation::Operation;
pub use status::{Letter, Lines, WorktreeStatus};
pub use worktree::Worktree;

/// Every `git diff` runs with these, so a repository's config never runs an external diff
/// (`diff.external`, `diff.<driver>.command`) or a textconv command, and a submodule's
/// config never runs at all (`SUBMODULES_UNREAD`).
const DIFF_SAFETY: [&str; 3] = ["--no-ext-diff", "--no-textconv", SUBMODULES_UNREAD];

/// `status` and `diff` check a submodule's working tree by running git inside it, under the
/// submodule's own config, whose filter drivers `run.rs` never sees. With this a submodule
/// counts as changed only when it points at another commit, never for edits inside it.
const SUBMODULES_UNREAD: &str = "--ignore-submodules=dirty";

/// A non-bare repository, held by its Main worktree.
pub struct Repository {
    main_worktree: PathBuf,
}

/// What one look at a folder learned: its repository, every Worktree, and where in them the
/// folder sits.
pub struct Located {
    pub repository: Repository,
    /// As `worktrees()` lists them.
    pub worktrees: Vec<Worktree>,
    /// The folder, canonical.
    pub folder: PathBuf,
    /// The Worktree holding the folder: the deepest, when one is nested in another.
    pub worktree: PathBuf,
    pub place: Place,
}

/// Where a located folder sits.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Place {
    MainWorktree,
    LinkedWorktree,
    /// Any other folder inside a Worktree, its git dir included.
    Subfolder,
}

impl Repository {
    /// Resolves any folder inside a repository (the Main worktree, a subfolder, a linked
    /// worktree, its `.git` folder) to the repository's Main worktree. Fails with
    /// `folderMissing`, `notARepository` (also for a file), `bareRepository` (also for a
    /// linked worktree of a bare repository), `gitMissing` or `gitFailed`.
    pub fn discover(path: &Path) -> CoreResult<Self> {
        Ok(Self::locate(path)?.repository)
    }

    /// `discover`, keeping what git said on the way: one git run. Fails as `discover`.
    pub fn locate(path: &Path) -> CoreResult<Located> {
        let folder = canonical_folder(path)?;
        let worktrees = list(&folder)?;
        let main = (worktrees.iter())
            .find(|worktree| worktree.main)
            .ok_or_else(|| {
                CoreError::new(
                    CoreErrorKind::BareRepository,
                    format!("{} is in a bare repository", path.display()),
                )
            })?;
        let main_worktree = canonical_folder(&main.path)?;
        let worktree = (worktrees.iter())
            .map(|worktree| &worktree.path)
            .filter(|worktree| folder.starts_with(worktree))
            .max_by_key(|worktree| worktree.components().count())
            .cloned()
            .unwrap_or_else(|| main_worktree.clone());
        let place = if folder == main_worktree {
            Place::MainWorktree
        } else if folder == worktree {
            Place::LinkedWorktree
        } else {
            Place::Subfolder
        };
        Ok(Located {
            repository: Self { main_worktree },
            worktrees,
            folder,
            worktree,
            place,
        })
    }

    /// Canonical.
    pub fn main_worktree(&self) -> &Path {
        &self.main_worktree
    }

    /// The Main worktree first, then linked ones in git's order. `folderMissing` once the
    /// Main worktree's folder is gone.
    pub fn worktrees(&self) -> CoreResult<Vec<Worktree>> {
        list(&canonical_folder(&self.main_worktree)?)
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
            &[
                "status",
                "--porcelain=v2",
                "-z",
                "--branch",
                "-uall",
                SUBMODULES_UNREAD,
            ],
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
            let mut args = vec!["diff", "--numstat", "-z"];
            args.extend_from_slice(&DIFF_SAFETY);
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

    /// The bytes git keeps for `path` (relative to `worktree`) at `rev`, as stored: no
    /// textconv, no filter. `None` when there is no such file there: new since, a branch with
    /// no commits, a conflicted path's index, a folder or a submodule. Over
    /// `content::limit(path)` only the size is read.
    pub fn blob(&self, worktree: &Path, rev: Rev, path: &Path) -> CoreResult<Option<Blob>> {
        let path_text = path.to_string_lossy();
        let spec = match rev {
            Rev::Head => format!("HEAD:{path_text}"),
            Rev::Index => format!(":0:{path_text}"),
        };
        let Some(object) = verified(worktree, &spec)? else {
            return Ok(None);
        };
        let info = run::query(
            worktree,
            &["cat-file", "--batch-check=%(objecttype) %(objectsize)"],
            format!("{object}\n").into_bytes(),
        )?;
        let info = String::from_utf8_lossy(&info);
        let Some(size) =
            (info.trim().strip_prefix("blob ")).and_then(|size| size.parse::<u64>().ok())
        else {
            return Ok(None);
        };
        if size > content::limit(path) {
            return Ok(Some(Blob::TooLarge { size }));
        }
        Ok(Some(Blob::Bytes(run::git(
            worktree,
            &["cat-file", "blob", &object],
        )?)))
    }

    /// What changed in `path` (relative to `worktree`) between the versions `against`
    /// names; `None` when git lists no change, an untracked file included (git never diffs
    /// one). `from`, the old path of a staged rename, lets git pair the two; unpaired, `path`
    /// is diffed alone. An unmerged path is diffed last commit against working tree whatever
    /// `against` says, as `Letter::Conflicted`. A branch with no commits compares against
    /// nothing. Hunks carry no context, so their counts are `status`'s numstat.
    pub fn diff(
        &self,
        worktree: &Path,
        path: &Path,
        from: Option<&Path>,
        against: Against,
    ) -> CoreResult<Option<Diff>> {
        let path = path.to_string_lossy();
        let unmerged = run::git(
            worktree,
            &[
                "--literal-pathspecs",
                "ls-files",
                "--unmerged",
                "-z",
                "--",
                &path,
            ],
        )?;
        let conflicted = !unmerged.is_empty();
        let against = if conflicted { Against::All } else { against };
        let base = match against {
            Against::NotStaged => None,
            Against::All | Against::Staged => Some(head_or_empty_tree(worktree)?),
        };
        let run_on = |paths: &[&str]| -> CoreResult<diff::Parsed> {
            let mut args = vec![
                "--literal-pathspecs",
                "diff",
                "--raw",
                "-p",
                "-z",
                "-U0",
                // A repository's `diff.interHunkContext` would join hunks over unchanged lines.
                "--inter-hunk-context=0",
                "--no-color",
                // `diff.submodule=log` would read the submodule's own repository.
                "--submodule=short",
                "--no-abbrev",
                "-M",
            ];
            args.extend_from_slice(&DIFF_SAFETY);
            if against == Against::Staged {
                args.push("--cached");
            }
            args.extend(base.as_deref());
            args.push("--");
            args.extend_from_slice(paths);
            Ok(diff::parse(&run::git(worktree, &args)?))
        };
        let paired = match from {
            Some(from) if against != Against::NotStaged => {
                let from = from.to_string_lossy();
                let parsed = run_on(&[&from, &path])?;
                let renamed = matches!(&parsed.raw[..], [raw] if raw.renamed());
                renamed.then_some(parsed)
            }
            _ => None,
        };
        let parsed = match paired {
            Some(parsed) => parsed,
            None => run_on(&[&path])?,
        };
        Ok(parsed.raw.first().map(|raw| {
            let mut diff = diff::file(raw, &parsed.patch);
            if conflicted {
                diff.letter = Letter::Conflicted;
            }
            diff
        }))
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

impl Repository {
    /// The commit `rev` (a full or abbreviated sha) names in `worktree`, in full: its
    /// message, author and the files it changed against its first parent. `None` when
    /// `rev` is not a sha or names no commit there.
    pub fn commit(&self, worktree: &Path, rev: &str) -> CoreResult<Option<CommitDetails>> {
        if rev.is_empty() || !rev.bytes().all(|byte| byte.is_ascii_hexdigit()) {
            return Ok(None);
        }
        let Some(sha) = verified(worktree, &format!("{rev}^{{commit}}"))? else {
            return Ok(None);
        };
        let header = run::git(
            worktree,
            &[
                "show",
                "-s",
                "-z",
                "--no-show-signature",
                log::DETAILS_FORMAT,
                &sha,
                "--",
            ],
        )?;
        let changed = |listing: &str| {
            let mut args = vec![
                "show",
                "--format=",
                "-z",
                listing,
                "-M",
                "--diff-merges=first-parent",
                "--no-color",
                // `log.showSignature` would run the repository's `gpg.program`.
                "--no-show-signature",
            ];
            args.extend_from_slice(&DIFF_SAFETY);
            args.extend([sha.as_str(), "--"]);
            run::git(worktree, &args)
        };
        let names = changed("--name-status")?;
        let numstat = status::parse_numstat(&changed("--numstat")?);
        Ok(log::details(&header, &names, &numstat))
    }
}

/// The object `spec` names (`HEAD:path`, `:0:path`), or `None` when it names nothing.
fn verified(worktree: &Path, spec: &str) -> CoreResult<Option<String>> {
    let output = run::query(
        worktree,
        &["rev-parse", "--verify", "--quiet", spec],
        Vec::new(),
    )?;
    let object = String::from_utf8_lossy(&output).trim().to_owned();
    Ok((!object.is_empty()).then_some(object))
}

/// HEAD's commit, or on a branch with no commits the empty tree (in the repository's own
/// hash), which `hash-object` computes without writing it.
fn head_or_empty_tree(worktree: &Path) -> CoreResult<String> {
    if let Some(head) = verified(worktree, "HEAD")? {
        return Ok(head);
    }
    let tree = run::query(
        worktree,
        &["hash-object", "-t", "tree", "--stdin"],
        Vec::new(),
    )?;
    Ok(String::from_utf8_lossy(&tree).trim().to_owned())
}

/// `git rev-parse <which>` in `folder`, as a canonical path.
fn git_dir(folder: &Path, which: &str) -> CoreResult<PathBuf> {
    let output = run::git(folder, &["rev-parse", "--path-format=absolute", which])?;
    canonical_folder(Path::new(String::from_utf8_lossy(&output).trim()))
}

/// `folder` canonical.
fn list(folder: &Path) -> CoreResult<Vec<Worktree>> {
    let output = run::git(folder, &["worktree", "list", "--porcelain", "-z"])?;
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
    use fixtures::{TempDir, git, git_fails, git_out};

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
        assert_eq!(listed, [(app.clone(), true), (linked.clone(), false)]);

        let place = |folder: &Path| {
            let located = Repository::locate(folder).unwrap();
            assert_eq!(located.worktrees, worktrees, "from {}", folder.display());
            (located.place, located.worktree)
        };
        assert_eq!(place(&app), (Place::MainWorktree, app.clone()));
        assert_eq!(place(&linked), (Place::LinkedWorktree, linked.clone()));
        assert_eq!(
            place(&app.join("src/deep")),
            (Place::Subfolder, app.clone())
        );
        assert_eq!(place(&app.join(".git")), (Place::Subfolder, app));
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
    fn reading_a_signed_commit_never_runs_the_repositorys_gpg_program() {
        let temp = TempDir::new();
        let app = temp.0.join("app");
        fs::create_dir_all(&app).unwrap();
        git(&app, &["init", "-q", "-b", "main"]);
        fs::write(app.join("a.txt"), "a\n").unwrap();
        git(&app, &["add", "."]);
        git(&app, &["commit", "-q", "-m", "first"]);
        // A commit carrying a signature, which `log.showSignature` would have git verify.
        let tree = git_out(&app, &["rev-parse", "HEAD^{tree}"]);
        let object = temp.0.join("commit");
        fs::write(
            &object,
            format!(
                "tree {tree}\nauthor T <t@x> 1700000000 +0000\ncommitter T <t@x> 1700000000 +0000\n\
                 gpgsig -----BEGIN PGP SIGNATURE-----\n \n -----END PGP SIGNATURE-----\n\nsigned\n"
            ),
        )
        .unwrap();
        let sha = git_out(
            &app,
            &[
                "hash-object",
                "-t",
                "commit",
                "-w",
                object.to_str().unwrap(),
            ],
        );
        let ran = temp.0.join("ran");
        let program = temp.0.join("gpg.sh");
        fs::write(&program, format!("#!/bin/sh\ntouch '{}'\n", ran.display())).unwrap();
        fs::set_permissions(
            &program,
            std::os::unix::fs::PermissionsExt::from_mode(0o755),
        )
        .unwrap();
        git(&app, &["config", "gpg.program", program.to_str().unwrap()]);
        git(&app, &["config", "log.showSignature", "true"]);

        let repository = Repository::discover(&app).unwrap();
        assert!(repository.commit(&app, &sha).unwrap().is_some());
        assert!(!ran.exists(), "git ran the repository's gpg.program");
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
    fn status_and_diff_never_run_a_filter_driver_from_a_submodules_config() {
        let temp = TempDir::new();
        let lib = temp.0.join("lib");
        let app = temp.0.join("app");
        let ran = temp.0.join("filter ran");
        for folder in [&lib, &app] {
            fs::create_dir_all(folder).unwrap();
            git(folder, &["init", "-q", "-b", "main"]);
            fs::write(folder.join("f.txt"), "a\n").unwrap();
            git(folder, &["add", "."]);
            git(folder, &["commit", "-q", "-m", "first"]);
        }
        git(
            &app,
            &[
                "-c",
                "protocol.file.allow=always",
                "submodule",
                "add",
                "-q",
                lib.to_str().unwrap(),
                "sub",
            ],
        );
        git(&app, &["commit", "-q", "-m", "sub"]);
        let sub = app.join("sub");
        let clean = format!("touch '{}'; cat", ran.display());
        git(&sub, &["config", "filter.y.clean", &clean]);
        git(&sub, &["config", "filter.y.required", "true"]);
        fs::write(sub.join(".gitattributes"), "* filter=y\n").unwrap();
        // Same size, new content: git has to re-read the file, through its clean filter.
        fs::write(sub.join("f.txt"), "b\n").unwrap();
        fs::write(app.join("f.txt"), "a\nb\n").unwrap();

        let repository = Repository::discover(&app).unwrap();
        let listed = |repository: &Repository| {
            let status = repository.status(&app).unwrap();
            (status.changes.iter())
                .map(|change| change.path.to_str().unwrap().to_owned())
                .collect::<Vec<_>>()
        };
        assert_eq!(
            listed(&repository),
            ["f.txt"],
            "edits inside it don't count"
        );
        repository
            .diff(&app, Path::new("sub"), None, Against::All)
            .unwrap();
        assert!(!ran.exists(), "a submodule's clean filter ran");

        fs::remove_file(sub.join(".gitattributes")).unwrap();
        git(&sub, &["commit", "-q", "-am", "b"]);
        assert_eq!(listed(&repository), ["f.txt", "sub"], "a new commit does");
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
    fn a_commit_reads_in_full_with_its_files_and_a_rev_that_is_not_a_sha_is_none() {
        let temp = TempDir::new();
        let app = temp.0.join("app");
        fs::create_dir_all(&app).unwrap();
        git(&app, &["init", "-q", "-b", "main"]);
        fs::write(app.join("a.txt"), "one\ntwo\n").unwrap();
        fs::write(app.join("old.md"), "a note that is long enough to pair\n").unwrap();
        git(&app, &["add", "."]);
        git(&app, &["commit", "-q", "-m", "first"]);
        fs::write(app.join("a.txt"), "one\n2\n3\n").unwrap();
        git(&app, &["mv", "old.md", "new.md"]);
        git(
            &app,
            &[
                "commit",
                "-qa",
                "-m",
                "second: change a\n\nAnd move the note.",
            ],
        );

        let repository = Repository::discover(&app).unwrap();
        let [second, _] = &repository.log(&app, 10).unwrap()[..] else {
            panic!("two commits");
        };
        let commit = repository.commit(&app, &second.sha).unwrap().unwrap();
        assert_eq!(commit.message, "second: change a\n\nAnd move the note.");
        assert_eq!(commit.author, "Test");
        assert!(commit.sha.starts_with(&second.sha) && commit.sha.len() == 40);
        let files: Vec<_> = (commit.files.iter())
            .map(|f| {
                (
                    f.path.to_str().unwrap(),
                    f.letter,
                    f.lines.map(|l| (l.added, l.removed)),
                )
            })
            .collect();
        assert_eq!(
            files,
            [
                ("a.txt", status::Letter::Modified, Some((2, 1))),
                ("new.md", status::Letter::Renamed, Some((0, 0))),
            ]
        );
        assert_eq!(commit.total, 2);

        for rev in ["--output=x", "HEAD", "", "0123456789abcdef"] {
            assert_eq!(repository.commit(&app, rev).unwrap(), None, "{rev}");
        }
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
    fn a_diff_reads_each_against_with_numstat_counts_and_pairs_a_staged_rename() {
        let temp = TempDir::new();
        let app = temp.0.join("app");
        fs::create_dir_all(&app).unwrap();
        git(&app, &["init", "-q", "-b", "main"]);
        fs::write(app.join("f.txt"), "a\nb\nc\nd\ne\nf\n").unwrap();
        fs::write(app.join("old.txt"), "x\ny\nz\nw\n").unwrap();
        fs::write(app.join("m.sh"), "s\n").unwrap();
        git(&app, &["add", "."]);
        git(&app, &["commit", "-q", "-m", "first"]);
        fs::write(app.join("f.txt"), "a\nB\nc\nd\ne\nf\n").unwrap();
        git(&app, &["add", "f.txt"]);
        fs::write(app.join("f.txt"), "a\nB\nc\nd\nE\nf\ng\n").unwrap();
        git(&app, &["mv", "old.txt", "new.txt"]);
        fs::write(app.join("new.txt"), "x\ny\nz\nW\n").unwrap();
        git(&app, &["add", "new.txt"]);
        git(&app, &["update-index", "--chmod=+x", "m.sh"]);

        let repository = Repository::discover(&app).unwrap();
        let diff = |path: &str, from: Option<&str>, against| {
            (repository.diff(&app, Path::new(path), from.map(Path::new), against)).unwrap()
        };
        let counts = |diff: &Diff| {
            let added: u32 = diff.hunks.iter().map(|hunk| hunk.new_lines).sum();
            let removed: u32 = diff.hunks.iter().map(|hunk| hunk.old_lines).sum();
            (added, removed)
        };
        let status = repository.status(&app).unwrap();
        let both = (status.changes.iter())
            .find(|change| change.path == Path::new("f.txt"))
            .unwrap();

        let all = diff("f.txt", None, Against::All).unwrap();
        let lines = both.lines.unwrap();
        assert_eq!(counts(&all), (lines.added, lines.removed));
        let staged = diff("f.txt", None, Against::Staged).unwrap();
        assert_eq!(
            staged.hunks,
            [Hunk {
                old_start: 2,
                old_lines: 1,
                new_start: 2,
                new_lines: 1
            }]
        );
        let not_staged = diff("f.txt", None, Against::NotStaged).unwrap();
        let lines = both.unstaged.unwrap().lines.unwrap();
        assert_eq!(counts(&not_staged), (lines.added, lines.removed));

        let renamed = diff("new.txt", Some("old.txt"), Against::All).unwrap();
        assert_eq!(renamed.letter, Letter::Renamed);
        assert_eq!(renamed.from.as_deref(), Some(Path::new("old.txt")));
        assert_eq!(counts(&renamed), (1, 1));
        assert_eq!(diff("new.txt", Some("old.txt"), Against::NotStaged), None);

        let mode = diff("m.sh", None, Against::Staged).unwrap();
        assert!(mode.hunks.is_empty());
        assert_eq!(
            mode.mode,
            Some(ModeChange {
                old: "100644".into(),
                new: "100755".into()
            })
        );

        fs::write(app.join("un tracked.txt"), "u\n").unwrap();
        assert_eq!(diff("un tracked.txt", None, Against::All), None);
    }

    #[test]
    fn a_blob_is_read_from_head_or_the_index_and_is_none_where_the_file_is_not() {
        let temp = TempDir::new();
        let app = temp.0.join("app");
        fs::create_dir_all(&app).unwrap();
        git(&app, &["init", "-q", "-b", "main"]);
        fs::write(app.join("f.txt"), "a\n").unwrap();
        git(&app, &["add", "f.txt"]);

        let repository = Repository::discover(&app).unwrap();
        let blob = |rev, path: &str| repository.blob(&app, rev, Path::new(path)).unwrap();
        assert_eq!(blob(Rev::Head, "f.txt"), None, "no commits yet");
        assert_eq!(
            blob(Rev::Index, "f.txt"),
            Some(Blob::Bytes(b"a\n".to_vec()))
        );
        let unborn = repository
            .diff(&app, Path::new("f.txt"), None, Against::All)
            .unwrap()
            .unwrap();
        assert_eq!(unborn.letter, Letter::Added);

        git(&app, &["commit", "-q", "-m", "first"]);
        fs::write(app.join("f.txt"), "b\n").unwrap();
        git(&app, &["add", "f.txt"]);
        assert_eq!(blob(Rev::Head, "f.txt"), Some(Blob::Bytes(b"a\n".to_vec())));
        assert_eq!(
            blob(Rev::Index, "f.txt"),
            Some(Blob::Bytes(b"b\n".to_vec()))
        );
        assert_eq!(blob(Rev::Head, "gone.txt"), None);
        assert_eq!(blob(Rev::Index, ":/f"), None);
    }

    #[test]
    fn a_diff_never_runs_an_external_diff_or_textconv_from_the_repository_config() {
        let temp = TempDir::new();
        let app = temp.0.join("app");
        let ran = temp.0.join("ran");
        fs::create_dir_all(&app).unwrap();
        git(&app, &["init", "-q", "-b", "main"]);
        fs::write(app.join("f.txt"), "a\n").unwrap();
        git(&app, &["add", "."]);
        git(&app, &["commit", "-q", "-m", "first"]);
        let command = format!("touch '{}'; true", ran.display());
        git(&app, &["config", "diff.external", &command]);
        git(&app, &["config", "diff.x.command", &command]);
        git(&app, &["config", "diff.x.textconv", &command]);
        fs::write(app.join(".gitattributes"), "* diff=x\n").unwrap();
        fs::write(app.join("f.txt"), "b\n").unwrap();

        let repository = Repository::discover(&app).unwrap();
        for against in [Against::All, Against::NotStaged] {
            let diff = repository
                .diff(&app, Path::new("f.txt"), None, against)
                .unwrap()
                .unwrap();
            assert_eq!(diff.hunks.len(), 1);
        }
        assert!(
            !ran.exists(),
            "git ran a command from the repository config"
        );
    }

    #[test]
    fn a_conflicted_file_is_diffed_against_the_last_commit_whatever_is_asked() {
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
        for against in [Against::All, Against::Staged, Against::NotStaged] {
            let diff = repository
                .diff(&app, Path::new("f.txt"), None, against)
                .unwrap()
                .unwrap();
            assert_eq!(diff.letter, Letter::Conflicted);
            let added: u32 = diff.hunks.iter().map(|hunk| hunk.new_lines).sum();
            assert_eq!(added, 4, "the markers and the other side show as added");
        }
        assert_eq!(
            repository
                .blob(&app, Rev::Index, Path::new("f.txt"))
                .unwrap(),
            None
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
