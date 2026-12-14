//! Live results: while a Window's run is done, each `WorktreeChanged` in its plan re-scans
//! only the changed paths and patches their entries in place. Changes are handled in order
//! on one thread of their own; a burst that queued up meanwhile is handled as one. Changes
//! that arrive while a run still scans wait for it to finish. A rescan batch, or a changed
//! `.gitignore` (git's list may change anywhere), restarts the run instead.

use std::{
    collections::{BTreeMap, BTreeSet, HashMap},
    iter,
    path::PathBuf,
    sync::{
        Mutex,
        mpsc::{Receiver, Sender},
    },
    thread,
};
use tauri::{AppHandle, Manager};
use tauri_specta::Event;

use super::Status;
use super::engine::{self, Listing, Plan};
use super::held::Held;
use super::runs::{self, SearchState};
use super::source::WorktreeFiles;
use crate::worktree_files::Confined;
use crate::worktree_watch::WorktreeChanged;

pub enum Message {
    Changed(WorktreeChanged),
    /// A run finished: changes waiting for it can apply.
    Settled,
}

/// Starts the thread that handles `changes` (sent through `live`); call once `SearchState`
/// is managed.
pub fn setup(app: &AppHandle, live: Sender<Message>, changes: Receiver<Message>) {
    WorktreeChanged::listen_any(app, move |event| {
        let _ = live.send(Message::Changed(event.payload));
    });
    let mut worker = Worker {
        app: app.clone(),
        pending: HashMap::new(),
        listings: BTreeMap::new(),
    };
    thread::spawn(move || {
        while let Ok(first) = changes.recv() {
            for message in iter::once(first).chain(changes.try_iter()) {
                if let Message::Changed(change) = message {
                    worker.note(change);
                }
            }
            worker.apply();
        }
    });
}

struct Worker {
    app: AppHandle,
    /// By Window label: the changes its run has not taken in yet.
    pending: HashMap<String, Pending>,
    /// Worktrees listed since they last changed, by Worktree.
    listings: BTreeMap<PathBuf, Listing<Confined>>,
}

#[derive(Default)]
struct Pending {
    run: u32,
    /// By Project.
    projects: BTreeMap<PathBuf, Changed>,
}

#[derive(Default)]
struct Changed {
    worktrees: BTreeSet<PathBuf>,
    /// Relative paths, each a file or a folder, in any of `worktrees`.
    files: BTreeSet<PathBuf>,
}

impl Worker {
    /// Notes `change` for every Window whose plan searches its Worktree.
    fn note(&mut self, change: WorktreeChanged) {
        self.listings.remove(&change.worktree);
        let restart = change.rescan
            || (change.files.iter()).any(|file| file.file_name() == Some(".gitignore".as_ref()));
        let state = self.app.state::<SearchState>();
        let mut runs = state.runs();
        for (label, run) in runs.iter_mut() {
            let Some(plan) = &run.plan else {
                continue;
            };
            let Some(scoped) =
                (plan.projects.iter()).find(|s| s.worktrees.contains(&change.worktree))
            else {
                continue;
            };
            if restart {
                self.pending.remove(label);
                let plan = run.plan.clone();
                runs::restart(&self.app, label.clone(), run, plan);
                continue;
            }
            if change.files.is_empty() {
                continue;
            }
            let number = run.held.lock().unwrap().run();
            let pending = self.pending.entry(label.clone()).or_default();
            if pending.run != number {
                *pending = Pending {
                    run: number,
                    ..Pending::default()
                };
            }
            let changed = pending.projects.entry(scoped.project.clone()).or_default();
            changed.worktrees.insert(change.worktree.clone());
            changed.files.extend(change.files.iter().cloned());
        }
    }

    /// Patches every Window whose run is done with its pending changes.
    fn apply(&mut self) {
        let labels: Vec<String> = self.pending.keys().cloned().collect();
        for label in labels {
            let (plan, held) = {
                let state = self.app.state::<SearchState>();
                let runs = state.runs();
                match runs.get(&label) {
                    Some(run) => (run.plan.clone(), run.held.clone()),
                    None => (None, Default::default()),
                }
            };
            let number = self.pending[&label].run;
            let status = {
                let held = held.lock().unwrap();
                held.is_run(number).then(|| held.status().clone())
            };
            match (plan, status) {
                (Some(_), Some(Status::Running { .. })) => continue,
                (Some(plan), Some(Status::Done { .. })) => {
                    let pending = self.pending.remove(&label).unwrap_or_default();
                    self.patch(&label, &plan, &held, number, pending);
                }
                // Gone, restarted since, or with nothing to keep live.
                _ => {
                    self.pending.remove(&label);
                }
            }
        }
        let planned: BTreeSet<PathBuf> = {
            let state = self.app.state::<SearchState>();
            let runs = state.runs();
            (runs.values())
                .filter_map(|run| run.plan.as_ref())
                .flat_map(|plan| &plan.projects)
                .flat_map(|scoped| scoped.worktrees.iter().cloned())
                .collect()
        };
        self.listings
            .retain(|worktree, _| planned.contains(worktree));
    }

    fn patch(
        &mut self,
        label: &str,
        plan: &Plan,
        held: &Mutex<Held>,
        number: u32,
        pending: Pending,
    ) {
        let source = WorktreeFiles(self.app.clone());
        for (project, changed) in pending.projects {
            let Some(scoped) = plan.projects.iter().find(|s| s.project == project) else {
                continue;
            };
            for worktree in &scoped.worktrees {
                (self.listings.entry(worktree.clone()))
                    .or_insert_with(|| engine::listing(&source, worktree));
            }
            let listed = (changed.worktrees.into_iter())
                .filter(|worktree| scoped.worktrees.contains(worktree))
                .collect();
            let files = changed.files.into_iter().collect();
            let Ok(rescanned) =
                engine::rescan(&source, plan, scoped, &self.listings, listed, files)
            else {
                return;
            };
            let mut held = held.lock().unwrap();
            if !held.is_run(number) {
                return;
            }
            let ops = held.replace(rescanned);
            runs::send(&self.app, label, held.commit(ops));
        }
    }
}
