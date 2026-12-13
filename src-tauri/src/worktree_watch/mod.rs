//! Worktree watching: every registered Project's Worktrees are watched, hidden or not, and
//! `WorktreeChanged` tells every Window which files changed and whether git state moved. The
//! watch set follows the Registry (this module listens to `RegistryChanged`); a change to
//! git's worktree list, a HEAD or a Project's folder refreshes that Project in the Registry.

use serde::{Deserialize, Serialize};
use specta::Type;
use std::{
    collections::{BTreeMap, BTreeSet, HashMap, HashSet},
    fs,
    path::{Path, PathBuf},
    sync::{
        Arc, Mutex,
        mpsc::{self, Sender},
    },
    thread,
};
use tauri::{AppHandle, Manager, WebviewWindow, WindowEvent};
use tauri_specta::Event;

use crate::git::{GitChange, Layout, Repository};
use crate::registry::{self, Project, Refresh, Registry, RegistryChanged, RegistryState};
use crate::watch::{Batch, Depth, Watch, Watcher};

/// Over this many files left in one batch, `WorktreeChanged` asks for a rescan instead.
const RESCAN_OVER: usize = 1000;

/// Emitted to every Window when files under a Worktree or its git state changed.
#[derive(Debug, Clone, Serialize, Deserialize, Type, Event)]
#[serde(rename_all = "camelCase")]
pub struct WorktreeChanged {
    /// The Project's Main worktree.
    pub project: PathBuf,
    pub worktree: PathBuf,
    /// Relative to `worktree`. Gitignored files are left out unless a Window follows them.
    /// Empty when `rescan` is set.
    pub files: Vec<PathBuf>,
    /// HEAD, the index, refs or an in-progress operation moved.
    pub git: bool,
    /// Too much changed, or events were dropped: re-read everything under `worktree`.
    pub rescan: bool,
}

pub struct WorktreeWatchState(Arc<Mutex<Followed>>);

impl WorktreeWatchState {
    /// Sets the gitignored `paths` (relative to `worktree`) that `window` follows there,
    /// replacing its previous set: changes to them, or to anything under them, are sent
    /// after all. Each Window's sets are dropped when it is destroyed.
    #[expect(dead_code, reason = "first caller: file-reader's window_view module")]
    pub fn follow(&self, window: &WebviewWindow, worktree: &Path, paths: Vec<PathBuf>) {
        let label = window.label().to_owned();
        let mut followed = self.0.lock().unwrap();
        if !followed.0.contains_key(&label) {
            let shared = self.0.clone();
            let destroyed = label.clone();
            window.on_window_event(move |event| {
                if matches!(event, WindowEvent::Destroyed) {
                    shared.lock().unwrap().0.remove(&destroyed);
                }
            });
        }
        followed
            .0
            .entry(label)
            .or_default()
            .insert(worktree.to_owned(), paths);
    }
}

/// Window label → Worktree → the ignored paths that Window follows there.
#[derive(Default)]
struct Followed(HashMap<String, HashMap<PathBuf, Vec<PathBuf>>>);

impl Followed {
    fn covers(&self, worktree: &Path, file: &Path) -> bool {
        self.0
            .values()
            .filter_map(|worktrees| worktrees.get(worktree))
            .flatten()
            .any(|followed| file.starts_with(followed))
    }
}

enum Message {
    Registry(Registry),
    Batch(Origin, Batch),
}

/// The watch a batch came from.
#[derive(Clone)]
enum Origin {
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

/// Call after `watch::setup` and `registry::setup`.
pub fn setup(app: &AppHandle) {
    let (sender, receiver) = mpsc::channel();
    let followed = Arc::new(Mutex::new(Followed::default()));
    app.manage(WorktreeWatchState(followed.clone()));

    let forward = sender.clone();
    RegistryChanged::listen_any(app, move |event| {
        let _ = forward.send(Message::Registry(event.payload.0));
    });
    let _ = sender.send(Message::Registry(app.state::<RegistryState>().current()));

    let mut worker = Worker {
        app: app.clone(),
        sender,
        followed,
        projects: HashMap::new(),
    };
    // git blocks, so batches and Registry changes are handled in order on one thread of
    // their own, never on the watcher's.
    thread::spawn(move || {
        for message in receiver {
            match message {
                Message::Registry(registry) => worker.reconcile(&registry),
                Message::Batch(origin, batch) => worker.on_batch(origin, batch),
            }
        }
    });
}

struct Worker {
    app: AppHandle,
    sender: Sender<Message>,
    followed: Arc<Mutex<Followed>>,
    /// By Project path.
    projects: HashMap<PathBuf, Watched>,
}

struct Watched {
    /// What the Registry said when this was armed; it is armed again when that changes.
    armed_for: ArmedFor,
    /// `None` while the Project is Missing or git can't read it.
    repository: Option<Repository>,
    layout: Option<Layout>,
    worktrees: Vec<WatchedWorktree>,
    /// The common git dir when it is outside the Main worktree, or a Missing project's
    /// parent folder.
    #[expect(dead_code, reason = "held: dropping it stops the watch")]
    other: Option<Watch>,
}

#[derive(PartialEq)]
struct ArmedFor {
    missing: bool,
    worktrees: Vec<PathBuf>,
}

struct WatchedWorktree {
    /// As the Registry lists it.
    path: PathBuf,
    /// Canonical, as batches report paths.
    root: PathBuf,
    /// `None` when the watch couldn't start: the Worktree is still listed, without events.
    watch: Option<Watch>,
    /// Folders (relative) git reported ignored, so holding no tracked file. Cleared when the
    /// ignore rules or the index move.
    ignored_folders: HashSet<PathBuf>,
}

/// What one batch changed, by Worktree path.
type Changes = BTreeMap<PathBuf, Change>;

#[derive(Default)]
struct Change {
    files: Vec<PathBuf>,
    git: bool,
    rescan: bool,
}

impl Worker {
    fn reconcile(&mut self, registry: &Registry) {
        self.projects
            .retain(|path, _| registry.find(path).is_some());
        for project in &registry.projects {
            let armed_for = ArmedFor {
                missing: project.missing,
                worktrees: project.worktrees.iter().map(|w| w.path.clone()).collect(),
            };
            let current = self.projects.get(&project.path);
            if current.is_some_and(|watched| watched.armed_for == armed_for) {
                continue;
            }
            let previous = self.projects.remove(&project.path);
            let watched = if project.missing {
                self.arm_missing(project, armed_for)
            } else {
                self.arm(project, armed_for, previous)
            };
            self.projects.insert(project.path.clone(), watched);
            // The folder may have come or gone since the Registry last looked, with no batch
            // left to say so.
            if project.path.exists() == project.missing {
                self.refresh(&project.path);
            }
        }
    }

    fn arm(&self, project: &Project, armed_for: ArmedFor, previous: Option<Watched>) -> Watched {
        let mut previous: HashMap<PathBuf, WatchedWorktree> = previous
            .into_iter()
            .flat_map(|watched| watched.worktrees)
            .filter(|worktree| worktree.watch.is_some())
            .map(|worktree| (worktree.path.clone(), worktree))
            .collect();
        let worktrees = project
            .worktrees
            .iter()
            .map(|worktree| {
                previous
                    .remove(&worktree.path)
                    .unwrap_or_else(|| self.watch_worktree(&project.path, &worktree.path))
            })
            .collect();
        let repository = Repository::discover(&project.path).ok();
        let layout = repository
            .as_ref()
            .and_then(|repository| repository.layout().ok());
        let other = layout
            .as_ref()
            .filter(|layout| !layout.common().starts_with(&project.path))
            .and_then(|layout| {
                let origin = Origin::GitDir {
                    project: project.path.clone(),
                };
                self.watch(layout.common(), Depth::Recursive, origin)
            });
        Watched {
            armed_for,
            repository,
            layout,
            worktrees,
            other,
        }
    }

    fn arm_missing(&self, project: &Project, armed_for: ArmedFor) -> Watched {
        let origin = Origin::Parent {
            project: project.path.clone(),
        };
        Watched {
            armed_for,
            repository: None,
            layout: None,
            worktrees: Vec::new(),
            other: (project.path.parent())
                .and_then(|parent| self.watch(parent, Depth::Folder, origin)),
        }
    }

    fn watch_worktree(&self, project: &Path, worktree: &Path) -> WatchedWorktree {
        let origin = Origin::Worktree {
            project: project.to_owned(),
            worktree: worktree.to_owned(),
        };
        WatchedWorktree {
            path: worktree.to_owned(),
            root: fs::canonicalize(worktree).unwrap_or_else(|_| worktree.to_owned()),
            watch: self.watch(worktree, Depth::Recursive, origin),
            ignored_folders: HashSet::new(),
        }
    }

    fn watch(&self, path: &Path, depth: Depth, origin: Origin) -> Option<Watch> {
        let sender = self.sender.clone();
        let on_batch = move |batch| {
            let _ = sender.send(Message::Batch(origin.clone(), batch));
        };
        self.app
            .state::<Watcher>()
            .watch(path, depth, on_batch)
            .ok()
    }

    fn on_batch(&mut self, origin: Origin, batch: Batch) {
        match origin {
            Origin::Worktree { project, worktree } => {
                self.on_worktree_batch(&project, &worktree, batch)
            }
            Origin::GitDir { project } => self.on_git_dir_batch(&project, batch),
            Origin::Parent { project } => {
                if batch.rescan || batch.paths.contains(&project) {
                    self.refresh(&project);
                }
            }
        }
    }

    fn on_worktree_batch(&mut self, project: &Path, worktree: &Path, batch: Batch) {
        let Some(root) = self
            .projects
            .get(project)
            .and_then(|watched| watched.worktree(worktree))
            .map(|watched| watched.root.clone())
        else {
            return;
        };
        // Overlapping watches each get the path; only the deepest Worktree's keeps it.
        let owned: Vec<PathBuf> = batch
            .paths
            .into_iter()
            .filter(|path| self.owner(path) == Some(root.as_path()))
            .collect();
        let Some(watched) = self.projects.get_mut(project) else {
            return;
        };

        let mut changes = Changes::new();
        let mut refresh = batch.rescan;
        let mut files = Vec::new();
        for path in owned {
            if path == root {
                refresh |= !root.exists();
            } else if watched
                .layout
                .as_ref()
                .is_some_and(|layout| layout.contains(&path))
            {
                refresh |= watched.note_git_path(&path, &mut changes);
            } else if let Ok(file) = path.strip_prefix(&root)
                // A linked Worktree's `.git` file, or a git dir git couldn't describe.
                && !file.starts_with(".git")
            {
                files.push(file.to_owned());
            }
        }

        let Some(watched_worktree) = watched.worktrees.iter_mut().find(|w| w.path == worktree)
        else {
            return;
        };
        if files.iter().any(|file| file.ends_with(".gitignore")) {
            watched_worktree.ignored_folders.clear();
        }
        let files = if batch.rescan {
            Vec::new()
        } else {
            unignored(
                &self.followed,
                watched.repository.as_ref(),
                watched_worktree,
                files,
            )
        };
        let change = changes.entry(worktree.to_owned()).or_default();
        change.git |= batch.rescan;
        change.rescan = batch.rescan || files.len() > RESCAN_OVER;
        if !change.rescan {
            change.files = files;
        }

        self.emit(project, changes);
        if refresh {
            self.refresh(project);
        }
    }

    fn on_git_dir_batch(&mut self, project: &Path, batch: Batch) {
        let Some(watched) = self.projects.get_mut(project) else {
            return;
        };
        let mut changes = Changes::new();
        let mut refresh = batch.rescan;
        if batch.rescan {
            watched.flag_every_worktree(&mut changes);
        }
        for path in &batch.paths {
            refresh |= watched.note_git_path(path, &mut changes);
        }
        self.emit(project, changes);
        if refresh {
            self.refresh(project);
        }
    }

    /// The deepest watched Worktree root holding `path`: linked Worktrees can sit inside the
    /// Main worktree, and Projects inside each other.
    fn owner(&self, path: &Path) -> Option<&Path> {
        self.projects
            .values()
            .flat_map(|watched| &watched.worktrees)
            .filter(|worktree| worktree.watch.is_some() && path.starts_with(&worktree.root))
            .map(|worktree| worktree.root.as_path())
            .max_by_key(|root| root.components().count())
    }

    fn emit(&self, project: &Path, changes: Changes) {
        for (worktree, change) in changes {
            if change.files.is_empty() && !change.git && !change.rescan {
                continue;
            }
            let _ = WorktreeChanged {
                project: project.to_owned(),
                worktree,
                files: change.files,
                git: change.git,
                rescan: change.rescan,
            }
            .emit(&self.app);
        }
    }

    /// The Registry then emits `RegistryChanged` if anything changed, which re-arms the
    /// Project. A failed refresh keeps the last-known Worktrees, as a launch refresh does.
    fn refresh(&self, project: &Path) {
        let _ = registry::refresh(&self.app, Refresh::Project(project));
    }
}

impl Watched {
    fn worktree(&self, path: &Path) -> Option<&WatchedWorktree> {
        self.worktrees.iter().find(|worktree| worktree.path == path)
    }

    /// Notes a change to `path` under a git dir; true when the Project needs a refresh.
    fn note_git_path(&mut self, path: &Path, changes: &mut Changes) -> bool {
        let Some(change) = self
            .layout
            .as_ref()
            .and_then(|layout| layout.classify(path))
        else {
            return false;
        };
        match change {
            GitChange::Head(worktree) => {
                self.flag_worktree(&worktree, changes);
                true
            }
            GitChange::Worktree(worktree) => {
                self.flag_worktree(&worktree, changes);
                false
            }
            GitChange::Refs => {
                self.flag_every_worktree(changes);
                false
            }
            GitChange::Excludes => {
                for worktree in &mut self.worktrees {
                    worktree.ignored_folders.clear();
                }
                self.flag_every_worktree(changes);
                false
            }
            GitChange::WorktreeList => true,
        }
    }

    fn flag_worktree(&mut self, path: &Path, changes: &mut Changes) {
        if let Some(worktree) = self.worktrees.iter_mut().find(|w| w.path == path) {
            // The index decides what is tracked, and a tracked file is never ignored.
            worktree.ignored_folders.clear();
            changes.entry(worktree.path.clone()).or_default().git = true;
        }
    }

    fn flag_every_worktree(&self, changes: &mut Changes) {
        for worktree in &self.worktrees {
            changes.entry(worktree.path.clone()).or_default().git = true;
        }
    }
}

/// Leaves out the files git ignores, unless a Window follows them. When git can't answer,
/// every file is kept: a spurious change beats a lost one.
fn unignored(
    followed: &Mutex<Followed>,
    repository: Option<&Repository>,
    worktree: &mut WatchedWorktree,
    files: Vec<PathBuf>,
) -> Vec<PathBuf> {
    let mut kept = Vec::new();
    let mut unknown = Vec::new();
    {
        let followed = followed.lock().unwrap();
        for file in files {
            if followed.covers(&worktree.path, &file) {
                kept.push(file);
            } else if !file
                .ancestors()
                .any(|folder| worktree.ignored_folders.contains(folder))
            {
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
    match repository.ignored(&worktree.path, &query) {
        Ok(ignored) => {
            let ignored: HashSet<PathBuf> = ignored.into_iter().collect();
            worktree.ignored_folders.extend(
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::git::fixtures::{TempDir, git};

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
        let mut worktree = WatchedWorktree {
            path: app.clone(),
            root: app.clone(),
            watch: None,
            ignored_folders: HashSet::new(),
        };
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
        let kept = unignored(&followed, Some(&repository), &mut worktree, changed);

        assert_eq!(kept, paths(&["build.log", "src/a.rs", "dist/keep.js"]));
    }
}
