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
use batches::{Origin, Outcome, Projects, Tracked};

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
    projects: Projects<Watch>,
}

impl Worker {
    fn reconcile(&mut self, registry: &Registry) {
        self.projects.retain_registered(registry);
        for project in &registry.projects {
            if self.projects.is_armed_for(project) {
                continue;
            }
            let previous = self.projects.untrack(&project.path);
            let tracked = if project.missing {
                self.arm_missing(project)
            } else {
                self.arm(project, previous)
            };
            self.projects.track(project.path.clone(), tracked);
            // The folder may have come or gone since the Registry last looked, with no batch
            // left to say so.
            if project.path.exists() == project.missing {
                self.refresh(&project.path);
            }
        }
    }

    /// Reuses the `previous` watches of Worktrees still listed.
    fn arm(&self, project: &Project, mut previous: HashMap<PathBuf, Watch>) -> Tracked<Watch> {
        let worktrees = (project.worktrees.iter())
            .map(|worktree| {
                let path = worktree.path.clone();
                let watch = previous.remove(&path).or_else(|| {
                    let origin = Origin::Worktree {
                        project: project.path.clone(),
                        worktree: path.clone(),
                    };
                    self.watch(&path, Depth::Recursive, origin)
                });
                (path, watch)
            })
            .collect();
        let repository = Repository::discover(&project.path).ok();
        let layout = (repository.as_ref()).and_then(|repository| repository.layout().ok());
        let git_dir = layout
            .as_ref()
            .filter(|layout| !layout.common().starts_with(&project.path))
            .and_then(|layout| {
                let origin = Origin::GitDir {
                    project: project.path.clone(),
                };
                self.watch(layout.common(), Depth::Recursive, origin)
            });
        Tracked::present(repository, layout, worktrees, git_dir)
    }

    fn arm_missing(&self, project: &Project) -> Tracked<Watch> {
        let origin = Origin::Parent {
            project: project.path.clone(),
        };
        let parent =
            (project.path.parent()).and_then(|parent| self.watch(parent, Depth::Folder, origin));
        Tracked::missing(project, parent)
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
