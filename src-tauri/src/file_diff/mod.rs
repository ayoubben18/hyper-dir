//! File diff: one file's Diff for a Split, both versions with git's changed line ranges.
//! The last commit and index versions come from the Git seam (`Repository::blob`), the
//! working tree's through Worktree files; each side is classified by `content`, so a Diff
//! has the File view's limits. A `stale` resource: each read runs off the main thread and
//! carries a fresh `revision`.

use serde::Serialize;
use specta::Type;
use std::path::{Path, PathBuf};
use tauri::AppHandle;

use crate::blocking::off_main;
use crate::content::{self, FileContent};
use crate::error::CoreResult;
use crate::git::{Against, Blob, Diff, Hunk, Letter, ModeChange, Repository, Rev};
use crate::revision;
use crate::worktree_files::{self, Confined, confine};

/// One file's Diff. Sizes are in bytes.
#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct FileDiff {
    /// From `revision::next()`: the UI drops a read older than the one it holds.
    pub revision: u32,
    pub kind: DiffKind,
    /// The version the Diff starts from; `None` where there is none (`added`, `untracked`)
    /// or it is not read (`submodule`, `noChanges`).
    pub old: Option<FileContent>,
    /// The version it ends at; `None` where there is none (`deleted`) or it is not read.
    pub new: Option<FileContent>,
    /// git's changed line ranges, in order; an untracked text file is one hunk of every
    /// line. Empty when git found the content binary: a text side then reads as `binary`.
    pub hunks: Vec<Hunk>,
    /// Lines added and removed, summed from `hunks`: the Changes counts.
    pub added: u32,
    pub removed: u32,
    /// The file mode changed, alone (`modeOnly`) or beside other changes.
    pub mode: Option<ModeChange>,
}

/// What happened to the file between the two versions.
#[derive(Debug, Clone, PartialEq, Serialize, Type)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum DiffKind {
    Changed,
    /// New in the index (on a branch with no commits, every file is).
    Added,
    /// Not known to git: every line added.
    Untracked,
    Deleted,
    /// `from` is the old path, relative to the Worktree.
    Renamed {
        from: PathBuf,
    },
    /// Unmerged: always the last commit against the working tree, markers as added lines.
    Conflicted,
    /// A submodule now points at another commit; full shas, `None` where it is absent.
    Submodule {
        old: Option<String>,
        new: Option<String>,
    },
    /// Only the file mode changed (see `mode`).
    ModeOnly,
    /// git lists no change between the two versions any more.
    NoChanges,
}

/// The Diff of `path` (relative to `worktree`) between the versions `against` names. `from`
/// is the old path of a staged rename. Both paths are confined to the Worktree first
/// (`outsideWorktree`, `notRegistered`, `folderMissing` as for `file_read`).
#[tauri::command]
pub async fn file_diff_get(
    app: AppHandle,
    worktree: PathBuf,
    path: PathBuf,
    from: Option<PathBuf>,
    against: Against,
) -> CoreResult<FileDiff> {
    off_main(move || {
        let revision = revision::next();
        let file = confine(&app, &worktree, &path)?;
        if let Some(from) = &from {
            confine(&app, &worktree, from)?;
        }
        let repository = Repository::discover(file.project())?;
        read(
            &repository,
            &file,
            &path,
            from.as_deref(),
            against,
            revision,
        )
    })
    .await
}

/// `path` as the UI named it, for git (which tracks a symlink as itself); `file` for its
/// working tree version.
fn read(
    repository: &Repository,
    file: &Confined,
    path: &Path,
    from: Option<&Path>,
    against: Against,
    revision: u32,
) -> CoreResult<FileDiff> {
    let worktree = file.worktree();
    let Some(diff) = repository.diff(worktree, path, from, against)? else {
        return untracked_or_unchanged(repository, file, path, against, revision);
    };
    let Diff {
        letter,
        from,
        hunks,
        binary,
        mode,
        submodule,
    } = diff;
    let (added, removed) = counts(&hunks);
    if let Some(moved) = submodule {
        return Ok(FileDiff {
            revision,
            kind: DiffKind::Submodule {
                old: moved.old,
                new: moved.new,
            },
            old: None,
            new: None,
            hunks,
            added,
            removed,
            mode: None,
        });
    }
    // A conflicted path has no index version: git diffed it against the last commit.
    let against = if letter == Letter::Conflicted {
        Against::All
    } else {
        against
    };
    let old_path = from.as_deref().unwrap_or(path);
    let old = match (letter, against) {
        (Letter::Added, _) => None,
        (_, Against::NotStaged) => blob(repository, worktree, Rev::Index, old_path)?,
        _ => blob(repository, worktree, Rev::Head, old_path)?,
    };
    let new = match (letter, against) {
        (Letter::Deleted, _) => None,
        (_, Against::Staged) => blob(repository, worktree, Rev::Index, path)?,
        _ => on_disk(file)?,
    };
    let kind = match (letter, from) {
        (Letter::Conflicted, _) => DiffKind::Conflicted,
        (_, Some(from)) => DiffKind::Renamed { from },
        (Letter::Added, _) => DiffKind::Added,
        (Letter::Deleted, _) => DiffKind::Deleted,
        _ if hunks.is_empty() && !binary && mode.is_some() => DiffKind::ModeOnly,
        _ => DiffKind::Changed,
    };
    let as_git_reads = |side: Option<FileContent>| side.map(|side| as_binary(side, binary));
    Ok(FileDiff {
        revision,
        kind,
        old: as_git_reads(old),
        new: as_git_reads(new),
        hunks,
        added,
        removed,
        mode,
    })
}

/// git lists no change: an untracked file (not in the index, on disk) is all added, unless
/// only staged changes were asked for; anything else has no changes left.
fn untracked_or_unchanged(
    repository: &Repository,
    file: &Confined,
    path: &Path,
    against: Against,
    revision: u32,
) -> CoreResult<FileDiff> {
    let unchanged = FileDiff {
        revision,
        kind: DiffKind::NoChanges,
        old: None,
        new: None,
        hunks: Vec::new(),
        added: 0,
        removed: 0,
        mode: None,
    };
    if against == Against::Staged || (repository.blob(file.worktree(), Rev::Index, path)?).is_some()
    {
        return Ok(unchanged);
    }
    let Some(new) = on_disk(file)? else {
        return Ok(unchanged);
    };
    let lines = match &new {
        FileContent::Text { text, .. } => content::line_count(text.as_bytes()),
        _ => 0,
    };
    let hunks = if lines > 0 {
        vec![Hunk {
            old_start: 0,
            old_lines: 0,
            new_start: 1,
            new_lines: lines,
        }]
    } else {
        Vec::new()
    };
    Ok(FileDiff {
        kind: DiffKind::Untracked,
        new: Some(new),
        hunks,
        added: lines,
        ..unchanged
    })
}

fn blob(
    repository: &Repository,
    worktree: &Path,
    rev: Rev,
    path: &Path,
) -> CoreResult<Option<FileContent>> {
    Ok(match repository.blob(worktree, rev, path)? {
        Some(Blob::Bytes(bytes)) => Some(content::classify(path, bytes)),
        Some(Blob::TooLarge { size }) => Some(FileContent::TooLarge { size: size as f64 }),
        None => None,
    })
}

/// The working tree version; `None` when it is gone from disk.
fn on_disk(file: &Confined) -> CoreResult<Option<FileContent>> {
    Ok(match worktree_files::read(file)?.content {
        FileContent::Missing => None,
        content => Some(content),
    })
}

/// git's verdict wins: a side `content` reads as text but git diffed as binary (a `binary`
/// or `-diff` attribute) is binary. Images stay images, to show before and after.
fn as_binary(side: FileContent, binary: bool) -> FileContent {
    match side {
        // The text's length; for lossy text that is near, not exact, the file's size.
        FileContent::Text { text, .. } if binary => FileContent::Binary {
            size: text.len() as f64,
        },
        side => side,
    }
}

fn counts(hunks: &[Hunk]) -> (u32, u32) {
    let added = hunks.iter().map(|hunk| hunk.new_lines).sum();
    let removed = hunks.iter().map(|hunk| hunk.old_lines).sum();
    (added, removed)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::git::fixtures::{TempDir, git};
    use crate::worktree_files::confined_in;
    use std::fs;

    #[test]
    fn each_kind_of_change_reads_its_two_versions_and_counts() {
        let temp = TempDir::new();
        let app = temp.0.join("app");
        fs::create_dir_all(&app).unwrap();
        git(&app, &["init", "-q", "-b", "main"]);
        fs::write(app.join("f.txt"), "a\nb\n").unwrap();
        fs::write(app.join("gone.txt"), "x\ny\n").unwrap();
        fs::write(app.join("package.lock"), "v1\n").unwrap();
        fs::write(app.join(".gitattributes"), "*.lock -diff\n").unwrap();
        git(&app, &["add", "."]);
        git(&app, &["commit", "-q", "-m", "first"]);
        fs::write(app.join("f.txt"), "a\nB\n").unwrap();
        git(&app, &["add", "f.txt"]);
        fs::write(app.join("f.txt"), "a\nB\nc").unwrap();
        fs::remove_file(app.join("gone.txt")).unwrap();
        fs::write(app.join("package.lock"), "v2\n").unwrap();
        fs::write(app.join("new.txt"), "1\n2\n3").unwrap();

        let repository = Repository::discover(&app).unwrap();
        let read_at = |path: &str, against| {
            read(
                &repository,
                &confined_in(&app, path),
                Path::new(path),
                None,
                against,
                1,
            )
            .unwrap()
        };
        let text = |side: &Option<FileContent>| match side {
            Some(FileContent::Text { text, .. }) => text.clone(),
            other => panic!("not text: {other:?}"),
        };

        let all = read_at("f.txt", Against::All);
        assert_eq!(all.kind, DiffKind::Changed);
        assert_eq!(
            (text(&all.old), text(&all.new)),
            ("a\nb\n".into(), "a\nB\nc".into())
        );
        assert_eq!((all.added, all.removed), (2, 1));
        let staged = read_at("f.txt", Against::Staged);
        assert_eq!(text(&staged.new), "a\nB\n");
        let not_staged = read_at("f.txt", Against::NotStaged);
        assert_eq!(text(&not_staged.old), "a\nB\n");
        assert_eq!((not_staged.added, not_staged.removed), (1, 0));

        let deleted = read_at("gone.txt", Against::All);
        assert_eq!(deleted.kind, DiffKind::Deleted);
        assert!(deleted.new.is_none());
        assert_eq!((deleted.added, deleted.removed), (0, 2));

        let untracked = read_at("new.txt", Against::All);
        assert_eq!(untracked.kind, DiffKind::Untracked);
        assert!(untracked.old.is_none());
        assert_eq!(untracked.added, 3);
        assert_eq!(
            read_at("new.txt", Against::Staged).kind,
            DiffKind::NoChanges
        );

        let lock = read_at("package.lock", Against::All);
        assert!(lock.hunks.is_empty());
        assert!(matches!(lock.new, Some(FileContent::Binary { size: 3.0 })));

        assert_eq!(
            read_at(".gitattributes", Against::All).kind,
            DiffKind::NoChanges
        );
    }

    #[test]
    fn an_untracked_file_is_every_line_added_until_it_is_gone() {
        let temp = TempDir::new();
        let app = temp.0.join("app");
        fs::create_dir_all(&app).unwrap();
        git(&app, &["init", "-q", "-b", "main"]);
        git(&app, &["commit", "-q", "--allow-empty", "-m", "first"]);
        fs::write(app.join("notes.txt"), "one\ntwo\nthree\nfour\n").unwrap();
        let repository = Repository::discover(&app).unwrap();
        let file = confined_in(&app, "notes.txt");
        let read_all = || {
            read(
                &repository,
                &file,
                Path::new("notes.txt"),
                None,
                Against::All,
                1,
            )
        };

        let untracked = read_all().unwrap();
        assert_eq!(untracked.kind, DiffKind::Untracked);
        assert_eq!((untracked.added, untracked.removed), (4, 0));
        assert_eq!(
            untracked.hunks,
            vec![Hunk {
                old_start: 0,
                old_lines: 0,
                new_start: 1,
                new_lines: 4,
            }]
        );
        assert!(matches!(
            untracked.new,
            Some(FileContent::Text { ref text, .. }) if text == "one\ntwo\nthree\nfour\n"
        ));

        fs::remove_file(app.join("notes.txt")).unwrap();
        let gone = read_all().unwrap();
        assert_eq!(gone.kind, DiffKind::NoChanges);
        assert_eq!((gone.added, gone.removed), (0, 0));
    }
}
