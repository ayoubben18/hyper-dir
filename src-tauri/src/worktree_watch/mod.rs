//! Worktree watching: every registered Project's Worktrees are watched, hidden or not, and
//! `WorktreeChanged` tells every Window which files changed and whether git state moved. The
//! watch set follows the Registry (this module listens to `RegistryChanged`); a change to
//! git's worktree list, a HEAD or a Project's folder refreshes that Project in the Registry.

use serde::{Deserialize, Serialize};
use specta::Type;
mod batches;
mod ignore;

use std::{
    collections::HashMap,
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

use crate::git::Repository;
use crate::registry::{self, Project, Refresh, Registry, RegistryChanged, RegistryState};
use crate::watch::{Batch, Depth, Watch, Watcher};
use batches::{Origin, Outcome, Projects, Tracked, TrackedWorktree};
use ignore::IgnoreFilter;

/// Emitted to every Window when files under a Worktree or its git state changed.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type, Event)]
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
        projects: Projects::default(),
        armed: HashMap::new(),
    };
    // git blocks, so batches and Registry changes are handled in order on one thread of
    // their own, never on the watcher's.
    thread::spawn(move || {
        for message in receiver {
            match message {
                Message::Registry(registry) => worker.reconcile(&registry),
                Message::Batch(origin, batch) => {
                    let outcome = worker.projects.on_batch(&origin, batch, &worker.followed);
                    worker.act(outcome);
                }
            }
        }
    });
}

struct Worker {
    app: AppHandle,
    sender: Sender<Message>,
    followed: Arc<Mutex<Followed>>,
    /// Present Projects, read by `batches`.
    projects: Projects,
    /// Every registered Project's watches, by Project path.
    armed: HashMap<PathBuf, Armed>,
}

/// One Project's watches: dropping them stops its batches.
struct Armed {
    /// What the Registry said when this was armed; it is armed again when that changes.
    armed_for: ArmedFor,
    /// By Worktree path; a Worktree whose watch couldn't start is left out.
    worktrees: HashMap<PathBuf, Watch>,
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

impl Worker {
    fn reconcile(&mut self, registry: &Registry) {
        let registered = |path: &PathBuf| registry.find(path).is_some();
        self.armed.retain(|path, _| registered(path));
        self.projects.0.retain(|path, _| registered(path));
        for project in &registry.projects {
            let armed_for = ArmedFor {
                missing: project.missing,
                worktrees: project.worktrees.iter().map(|w| w.path.clone()).collect(),
            };
            if (self.armed.get(&project.path)).is_some_and(|armed| armed.armed_for == armed_for) {
                continue;
            }
            let previous = self.armed.remove(&project.path);
            self.projects.0.remove(&project.path);
            let armed = if project.missing {
                self.arm_missing(project, armed_for)
            } else {
                self.arm(project, armed_for, previous)
            };
            self.armed.insert(project.path.clone(), armed);
            // The folder may have come or gone since the Registry last looked, with no batch
            // left to say so.
            if project.path.exists() == project.missing {
                self.refresh(&project.path);
            }
        }
    }

    /// Keeps the watches of Worktrees still listed, so no change between two is lost.
    fn arm(&mut self, project: &Project, armed_for: ArmedFor, previous: Option<Armed>) -> Armed {
        let mut previous = previous.map(|armed| armed.worktrees).unwrap_or_default();
        let mut watches = HashMap::new();
        let mut worktrees = Vec::new();
        for worktree in &project.worktrees {
            let path = &worktree.path;
            let watch = previous.remove(path).or_else(|| {
                let origin = Origin::Worktree {
                    project: project.path.clone(),
                    worktree: path.clone(),
                };
                self.watch(path, Depth::Recursive, origin)
            });
            worktrees.push(TrackedWorktree {
                path: path.clone(),
                root: fs::canonicalize(path).unwrap_or_else(|_| path.clone()),
                watched: watch.is_some(),
                ignore: IgnoreFilter::default(),
            });
            watches.extend(watch.map(|watch| (path.clone(), watch)));
        }
        let repository = Repository::discover(&project.path).ok();
        let layout = (repository.as_ref()).and_then(|repository| repository.layout().ok());
        let other = layout
            .as_ref()
            .filter(|layout| !layout.common().starts_with(&project.path))
            .and_then(|layout| {
                let origin = Origin::GitDir {
                    project: project.path.clone(),
                };
                self.watch(layout.common(), Depth::Recursive, origin)
            });
        self.projects.0.insert(
            project.path.clone(),
            Tracked {
                repository,
                layout,
                worktrees,
            },
        );
        Armed {
            armed_for,
            worktrees: watches,
            other,
        }
    }

    fn arm_missing(&self, project: &Project, armed_for: ArmedFor) -> Armed {
        let origin = Origin::Parent {
            project: project.path.clone(),
        };
        Armed {
            armed_for,
            worktrees: HashMap::new(),
            other: (project.path.parent())
                .and_then(|parent| self.watch(parent, Depth::Folder, origin)),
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

    fn act(&self, outcome: Outcome) {
        for event in outcome.events {
            let _ = event.emit(&self.app);
        }
        if let Some(project) = outcome.refresh {
            self.refresh(&project);
        }
    }

    /// The Registry then emits `RegistryChanged` if anything changed, which re-arms the
    /// Project. A failed refresh keeps the last-known Worktrees, as a launch refresh does.
    fn refresh(&self, project: &Path) {
        let _ = registry::refresh(&self.app, Refresh::Project(project));
    }
}
