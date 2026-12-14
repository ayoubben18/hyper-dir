//! Git status: every registered Worktree's branch, Upstream, Changes, Operation in progress
//! and recent commits, kept current and sent to every Window as one `GitStatusChanged` per
//! Worktree. Computed at launch, for each Worktree new to the Registry (this module listens
//! to `RegistryChanged`), after each `WorktreeChanged` (files or git) and on
//! `git_status_refresh`. A Missing project's Worktrees have none. Never fetches.
//! `git_commit_get` reads one of the listed commits in full.

mod schedule;

use serde::{Deserialize, Serialize};
use specta::Type;
use std::{
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
    time::{SystemTime, UNIX_EPOCH},
};
use tauri::{AppHandle, Manager, State};
use tauri_specta::Event;

use crate::blocking::off_main;
use crate::error::CoreResult;
use crate::git::{Commit, CommitDetails, Letter, Lines, Operation, Repository, WorktreeStatus};
use crate::registry::{Registry, RegistryChanged, RegistryState};
use crate::revision;
use crate::worktree_files::{confine, line_count};
use crate::worktree_watch::WorktreeChanged;
use schedule::Schedule;

/// Recent commits each Worktree lists.
const COMMITS: usize = 10;

/// One Worktree's git status as last computed.
#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct GitStatus {
    /// The Project's Main worktree.
    pub project: PathBuf,
    pub worktree: PathBuf,
    /// From `revision::next()`, per Worktree: the UI drops a status older than the one it
    /// holds for that Worktree.
    pub revision: u32,
    /// When it was computed, in Unix seconds.
    pub checked: f64,
    /// Untracked text files carry their line count as `lines.added`.
    pub status: WorktreeStatus,
    pub operation: Option<Operation>,
    /// The last few commits of HEAD, newest first.
    pub commits: Vec<Commit>,
}

/// Every Worktree's last computed status, in no order. A Worktree not yet computed, or
/// whose git failed every time, is absent; one that left the Registry may linger, so the UI
/// reads statuses through the Registry.
#[derive(Debug, Clone, Serialize, Type)]
pub struct GitStatuses {
    /// From `revision::next()` at the read.
    pub revision: u32,
    pub worktrees: Vec<GitStatus>,
}

/// Emitted to every Window each time one Worktree's status is computed.
#[derive(Debug, Clone, Serialize, Deserialize, Type, Event)]
pub struct GitStatusChanged(pub GitStatus);

pub struct GitStatusState(Arc<Mutex<Schedule>>);

/// Call after `registry::setup` and `worktree_watch::setup`.
pub fn setup(app: &AppHandle) {
    let schedule = Arc::new(Mutex::new(Schedule::default()));
    app.manage(GitStatusState(schedule));

    let handle = app.clone();
    RegistryChanged::listen_any(app, move |event| reconcile(&handle, &event.payload.0));
    let handle = app.clone();
    WorktreeChanged::listen_any(app, move |event| {
        request(&handle, [event.payload.worktree.clone()])
    });
    reconcile(app, &app.state::<RegistryState>().current());
}

#[tauri::command]
pub fn git_status_get(state: State<'_, GitStatusState>) -> CoreResult<GitStatuses> {
    Ok(GitStatuses {
        revision: revision::next(),
        worktrees: state.0.lock().unwrap().cached(),
    })
}

/// Computes every registered Worktree again; each answer arrives as `GitStatusChanged`.
#[tauri::command]
pub fn git_status_refresh(app: AppHandle, state: State<'_, GitStatusState>) -> CoreResult<()> {
    let every = state.0.lock().unwrap().known();
    request(&app, every);
    Ok(())
}

/// One commit of a Worktree in full, or `None` when `sha` names none there.
#[derive(Debug, Clone, Serialize, Type)]
pub struct CommitShown {
    /// From `revision::next()`: the UI drops a read older than the one it holds.
    pub revision: u32,
    pub commit: Option<CommitDetails>,
}

/// The commit `sha` (as a `Commit` lists it) of `worktree`, a Worktree of a registered
/// Project (`notRegistered`, `folderMissing` as for `file_read`), in full.
#[tauri::command]
pub async fn git_commit_get(
    app: AppHandle,
    worktree: PathBuf,
    sha: String,
) -> CoreResult<CommitShown> {
    off_main(move || {
        let revision = revision::next();
        let root = confine(&app, &worktree, Path::new(""))?;
        let repository = Repository::discover(root.project())?;
        Ok(CommitShown {
            revision,
            commit: repository.commit(root.worktree(), &sha)?,
        })
    })
    .await
}

/// Follows the Registry: Worktrees new to it are computed, those that left it are dropped.
fn reconcile(app: &AppHandle, registry: &Registry) {
    let worktrees = (registry.projects.iter())
        .filter(|project| !project.missing)
        .flat_map(|project| {
            (project.worktrees.iter()).map(|worktree| (worktree.path.clone(), project.path.clone()))
        })
        .collect();
    let state = app.state::<GitStatusState>();
    let new = state.0.lock().unwrap().reconcile(worktrees);
    request(app, new);
}

fn request(app: &AppHandle, worktrees: impl IntoIterator<Item = PathBuf>) {
    let state = app.state::<GitStatusState>();
    let started = {
        let mut schedule = state.0.lock().unwrap();
        for worktree in worktrees {
            schedule.request(worktree);
        }
        schedule.start()
    };
    for (project, worktree) in started {
        spawn(app.clone(), project, worktree);
    }
}

fn spawn(app: AppHandle, project: PathBuf, worktree: PathBuf) {
    tauri::async_runtime::spawn(async move {
        let computed = {
            let (app, project, worktree) = (app.clone(), project.clone(), worktree.clone());
            off_main(move || compute(&app, &project, &worktree)).await
        };
        let state = app.state::<GitStatusState>();
        let (kept, started) = {
            let mut schedule = state.0.lock().unwrap();
            let kept = schedule.finish(&worktree, computed.ok());
            (kept, schedule.start())
        };
        if let Some(status) = kept {
            // Cached already; a Window that misses the event reads it on its next get.
            let _ = GitStatusChanged(status).emit(&app);
        }
        for (project, worktree) in started {
            spawn(app.clone(), project, worktree);
        }
    });
}

/// Blocks on git and on reading untracked files.
fn compute(app: &AppHandle, project: &Path, worktree: &Path) -> CoreResult<GitStatus> {
    let repository = Repository::discover(project)?;
    let mut status = repository.status(worktree)?;
    for change in &mut status.changes {
        if change.letter == Letter::Untracked {
            change.lines = confine(app, worktree, &change.path)
                .ok()
                .and_then(|file| line_count(&file))
                .map(|added| Lines { added, removed: 0 });
        }
    }
    let operation = repository.operation(worktree)?;
    let commits = repository.log(worktree, COMMITS)?;
    let checked =
        (SystemTime::now().duration_since(UNIX_EPOCH)).map_or(0.0, |since| since.as_secs_f64());
    Ok(GitStatus {
        project: project.to_owned(),
        worktree: worktree.to_owned(),
        revision: revision::next(),
        checked,
        status,
        operation,
        commits,
    })
}
