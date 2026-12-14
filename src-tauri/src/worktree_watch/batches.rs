//! What a batch means: which Worktree each changed path belongs to, the `WorktreeChanged`
//! events it makes and whether its Project needs a Registry refresh. Holds no watch and
//! never emits, so it is tested in-process.

use std::{
    collections::{BTreeMap, HashMap},
    path::{Path, PathBuf},
    sync::Mutex,
};

use super::{Followed, WorktreeChanged, ignore::IgnoreFilter};
use crate::git::{GitChange, Layout, Repository};
use crate::watch::Batch;

/// Over this many files left in one batch, `WorktreeChanged` asks for a rescan instead.
const RESCAN_OVER: usize = 1000;

/// The watch a batch came from.
#[derive(Clone)]
pub(super) enum Origin {
    Worktree {
        project: PathBuf,
        worktree: PathBuf,
    },
    /// The Project's common git dir, outside its Main worktree.
    GitDir {
        project: PathBuf,
    },
    /// The parent folder of a Missing project.
    Parent {
        project: PathBuf,
    },
}

/// What one batch calls for.
#[derive(Debug, Default, PartialEq)]
pub(super) struct Outcome {
    pub events: Vec<WorktreeChanged>,
    /// The Project to refresh in the Registry: its worktree list, a HEAD or its folder moved.
    pub refresh: Option<PathBuf>,
}

/// Every present Project being watched, by its path.
#[derive(Default)]
pub(super) struct Projects(pub HashMap<PathBuf, Tracked>);

/// What a Project's batches are read against.
pub(super) struct Tracked {
    /// `None` when git can't read the Project.
    pub repository: Option<Repository>,
    pub layout: Option<Layout>,
    pub worktrees: Vec<TrackedWorktree>,
}

pub(super) struct TrackedWorktree {
    /// As the Registry lists it.
    pub path: PathBuf,
    /// Canonical, as batches report paths.
    pub root: PathBuf,
    /// Its watch started. A Worktree without one gets no batches, so paths under it stay
    /// with the Worktree around it.
    pub watched: bool,
    pub ignore: IgnoreFilter,
}

/// What one batch changed, by Worktree path.
type Changes = BTreeMap<PathBuf, Change>;

#[derive(Default)]
struct Change {
    files: Vec<PathBuf>,
    git: bool,
    rescan: bool,
}

impl Projects {
    pub fn on_batch(
        &mut self,
        origin: &Origin,
        batch: Batch,
        followed: &Mutex<Followed>,
    ) -> Outcome {
        match origin {
            Origin::Worktree { project, worktree } => {
                self.on_worktree_batch(project, worktree, batch, followed)
            }
            Origin::GitDir { project } => self.on_git_dir_batch(project, batch),
            Origin::Parent { project } => Outcome {
                events: Vec::new(),
                refresh: (batch.rescan || batch.paths.contains(project)).then(|| project.clone()),
            },
        }
    }

    fn on_worktree_batch(
        &mut self,
        project: &Path,
        worktree: &Path,
        batch: Batch,
        followed: &Mutex<Followed>,
    ) -> Outcome {
        let Some(root) = (self.0.get(project))
            .and_then(|tracked| tracked.worktree(worktree))
            .map(|tracked| tracked.root.clone())
        else {
            return Outcome::default();
        };
        // Overlapping watches each get the path; only the deepest Worktree's keeps it.
        let owned: Vec<PathBuf> = (batch.paths.into_iter())
            .filter(|path| self.owner(path) == Some(root.as_path()))
            .collect();
        let Some(tracked) = self.0.get_mut(project) else {
            return Outcome::default();
        };

        let mut changes = Changes::new();
        let mut refresh = batch.rescan;
        let mut files = Vec::new();
        for path in owned {
            if path == root {
                refresh |= !root.exists();
            } else if (tracked.layout.as_ref()).is_some_and(|layout| layout.contains(&path)) {
                refresh |= tracked.note_git_path(&path, &mut changes);
            } else if let Ok(file) = path.strip_prefix(&root)
                // A linked Worktree's `.git` file, or a git dir git couldn't describe.
                && !file.starts_with(".git")
            {
                files.push(file.to_owned());
            }
        }

        let Tracked {
            repository,
            worktrees,
            ..
        } = tracked;
        let Some(ignore) = (worktrees.iter_mut())
            .find(|tracked| tracked.path == worktree)
            .map(|tracked| &mut tracked.ignore)
        else {
            return Outcome::default();
        };
        let files = if batch.rescan {
            Vec::new()
        } else {
            ignore.filter(followed, repository.as_ref(), worktree, files)
        };
        let change = changes.entry(worktree.to_owned()).or_default();
        change.git |= batch.rescan;
        change.rescan = batch.rescan || files.len() > RESCAN_OVER;
        if !change.rescan {
            change.files = files;
        }
        outcome(project, changes, refresh)
    }

    fn on_git_dir_batch(&mut self, project: &Path, batch: Batch) -> Outcome {
        let Some(tracked) = self.0.get_mut(project) else {
            return Outcome::default();
        };
        let mut changes = Changes::new();
        let mut refresh = batch.rescan;
        if batch.rescan {
            tracked.flag_every_worktree(&mut changes);
        }
        for path in &batch.paths {
            refresh |= tracked.note_git_path(path, &mut changes);
        }
        outcome(project, changes, refresh)
    }

    /// The deepest watched Worktree root holding `path`: linked Worktrees can sit inside the
    /// Main worktree, and Projects inside each other.
    fn owner(&self, path: &Path) -> Option<&Path> {
        (self.0.values())
            .flat_map(|tracked| &tracked.worktrees)
            .filter(|worktree| worktree.watched && path.starts_with(&worktree.root))
            .map(|worktree| worktree.root.as_path())
            .max_by_key(|root| root.components().count())
    }
}

impl Tracked {
    fn worktree(&self, path: &Path) -> Option<&TrackedWorktree> {
        self.worktrees.iter().find(|worktree| worktree.path == path)
    }

    /// Notes a change to `path` under a git dir; true when the Project needs a refresh.
    fn note_git_path(&mut self, path: &Path, changes: &mut Changes) -> bool {
        let Some(change) = (self.layout.as_ref()).and_then(|layout| layout.classify(path)) else {
            return false;
        };
        for worktree in &mut self.worktrees {
            worktree.ignore.note(&worktree.path, &change);
        }
        match change {
            GitChange::Head(worktree) => {
                flag(changes, &self.worktrees, &worktree);
                true
            }
            GitChange::Worktree(worktree) => {
                flag(changes, &self.worktrees, &worktree);
                false
            }
            GitChange::Refs | GitChange::Excludes => {
                self.flag_every_worktree(changes);
                false
            }
            GitChange::WorktreeList => true,
        }
    }

    fn flag_every_worktree(&self, changes: &mut Changes) {
        for worktree in &self.worktrees {
            changes.entry(worktree.path.clone()).or_default().git = true;
        }
    }
}

fn flag(changes: &mut Changes, worktrees: &[TrackedWorktree], path: &Path) {
    if worktrees.iter().any(|worktree| worktree.path == path) {
        changes.entry(path.to_owned()).or_default().git = true;
    }
}

fn outcome(project: &Path, changes: Changes, refresh: bool) -> Outcome {
    let events = (changes.into_iter())
        .filter(|(_, change)| !change.files.is_empty() || change.git || change.rescan)
        .map(|(worktree, change)| WorktreeChanged {
            project: project.to_owned(),
            worktree,
            files: change.files,
            git: change.git,
            rescan: change.rescan,
        })
        .collect();
    Outcome {
        events,
        refresh: refresh.then(|| project.to_owned()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::git::fixtures::{TempDir, git};
    use std::fs;

    fn project(repository: Option<Repository>, worktrees: &[(&Path, bool)]) -> Tracked {
        Tracked {
            layout: (repository.as_ref()).map(|repository| repository.layout().unwrap()),
            repository,
            worktrees: (worktrees.iter())
                .map(|(path, watched)| TrackedWorktree {
                    path: path.to_path_buf(),
                    root: path.to_path_buf(),
                    watched: *watched,
                    ignore: IgnoreFilter::default(),
                })
                .collect(),
        }
    }

    fn from(project: &Path, worktree: &Path) -> Origin {
        Origin::Worktree {
            project: project.to_owned(),
            worktree: worktree.to_owned(),
        }
    }

    fn batch(paths: &[PathBuf]) -> Batch {
        Batch {
            paths: paths.to_vec(),
            rescan: false,
        }
    }

    fn changed(project: &Path, worktree: &Path, files: &[&str], git: bool) -> WorktreeChanged {
        WorktreeChanged {
            project: project.to_owned(),
            worktree: worktree.to_owned(),
            files: files.iter().map(PathBuf::from).collect(),
            git,
            rescan: false,
        }
    }

    /// A repository at `<temp>/app` with a linked Worktree nested in it, at `app/wt/feat`.
    fn nested() -> (TempDir, PathBuf, PathBuf) {
        let temp = TempDir::new();
        let app = temp.0.join("app");
        fs::create_dir_all(&app).unwrap();
        git(&app, &["init", "-q", "-b", "main"]);
        git(&app, &["commit", "-q", "--allow-empty", "-m", "first"]);
        let feat = app.join("wt/feat");
        git(
            &app,
            &[
                "worktree",
                "add",
                "-q",
                "-b",
                "feat",
                feat.to_str().unwrap(),
            ],
        );
        (temp, app, feat)
    }

    #[test]
    fn a_file_in_a_nested_worktree_belongs_to_the_deepest_watched_one() {
        let (_temp, app, feat) = nested();
        let followed = Mutex::new(Followed::default());
        let paths = [app.join("src/a.rs"), feat.join("b.rs")];
        let repository = || Some(Repository::discover(&app).unwrap());
        let mut projects = Projects::default();
        projects.0.insert(
            app.clone(),
            project(repository(), &[(&app, true), (&feat, true)]),
        );

        let main = projects.on_batch(&from(&app, &app), batch(&paths), &followed);
        assert_eq!(main.events, [changed(&app, &app, &["src/a.rs"], false)]);
        let linked = projects.on_batch(&from(&app, &feat), batch(&paths[1..]), &followed);
        assert_eq!(linked.events, [changed(&app, &feat, &["b.rs"], false)]);
        assert_eq!(linked.refresh, None);

        projects.0.insert(
            app.clone(),
            project(repository(), &[(&app, true), (&feat, false)]),
        );
        let unwatched = projects.on_batch(&from(&app, &app), batch(&paths), &followed);
        assert_eq!(
            unwatched.events,
            [changed(&app, &app, &["src/a.rs", "wt/feat/b.rs"], false)]
        );
    }

    #[test]
    fn a_linked_worktrees_head_flags_it_and_refreshes_the_project() {
        let (_temp, app, feat) = nested();
        let followed = Mutex::new(Followed::default());
        let mut projects = Projects::default();
        let repository = Repository::discover(&app).unwrap();
        projects.0.insert(
            app.clone(),
            project(Some(repository), &[(&app, true), (&feat, true)]),
        );

        let head = app.join(".git/worktrees/feat/HEAD");
        let outcome = projects.on_batch(&from(&app, &app), batch(&[head]), &followed);
        assert_eq!(outcome.events, [changed(&app, &feat, &[], true)]);
        assert_eq!(outcome.refresh, Some(app.clone()));

        let refs = app.join(".git/refs/heads/feat");
        let outcome = projects.on_batch(&from(&app, &app), batch(&[refs]), &followed);
        assert_eq!(
            outcome.events,
            [
                changed(&app, &app, &[], true),
                changed(&app, &feat, &[], true)
            ]
        );
        assert_eq!(outcome.refresh, None);
    }

    #[test]
    fn too_many_files_or_dropped_events_ask_for_a_rescan() {
        let app = PathBuf::from("/code/app");
        let followed = Mutex::new(Followed::default());
        let mut projects = Projects::default();
        projects
            .0
            .insert(app.clone(), project(None, &[(&app, true)]));
        let rescan = |git| WorktreeChanged {
            rescan: true,
            ..changed(&app, &app, &[], git)
        };

        let at_most: Vec<PathBuf> = (0..RESCAN_OVER).map(|n| app.join(n.to_string())).collect();
        let outcome = projects.on_batch(&from(&app, &app), batch(&at_most), &followed);
        assert_eq!(outcome.events[0].files.len(), RESCAN_OVER);
        let over = [at_most, vec![app.join("one more")]].concat();
        let outcome = projects.on_batch(&from(&app, &app), batch(&over), &followed);
        assert_eq!(outcome.events, [rescan(false)]);

        let dropped = Batch {
            paths: Vec::new(),
            rescan: true,
        };
        let outcome = projects.on_batch(&from(&app, &app), dropped, &followed);
        assert_eq!(outcome.events, [rescan(true)]);
        assert_eq!(outcome.refresh, Some(app));
    }

    #[test]
    fn a_missing_project_coming_back_refreshes_it() {
        let app = PathBuf::from("/code/app");
        let followed = Mutex::new(Followed::default());
        let mut projects = Projects::default();
        let parent = Origin::Parent {
            project: app.clone(),
        };

        let other = batch(&[PathBuf::from("/code/other")]);
        assert_eq!(
            projects.on_batch(&parent, other, &followed),
            Outcome::default()
        );
        let outcome = projects.on_batch(&parent, batch(std::slice::from_ref(&app)), &followed);
        assert_eq!(outcome.refresh, Some(app));
    }
}
