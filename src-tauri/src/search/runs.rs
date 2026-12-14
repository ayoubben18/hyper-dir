//! One run per Window: its plan comes from the Window view, a different plan cancels the
//! running scan and starts another, and every batch is folded into the Window's held
//! results before it is sent, so a snapshot read and the patches after it line up. A plan
//! that only searches fewer Worktrees, once its run is done, drops their results in place.

use std::{
    collections::HashMap,
    sync::{
        Arc, Mutex, MutexGuard,
        atomic::{AtomicBool, Ordering::Relaxed},
        mpsc::{self, Sender},
    },
    thread,
};
use tauri::{AppHandle, Manager};
use tauri_specta::Event;

use super::engine::{self, Plan, Scoped};
use super::held::Held;
use super::live;
use super::source::WorktreeFiles;
use super::{Op, Query, SearchPatch, SearchResults, Status};
use crate::registry::{Registry, RegistryChanged, RegistryState};
use crate::revision;
use crate::window_view::{self, SearchScope, WindowView, WindowViewChanged};

pub struct SearchState {
    /// By Window label.
    runs: Mutex<HashMap<String, WindowRun>>,
    live: Sender<live::Message>,
}

#[derive(Default)]
pub(super) struct WindowRun {
    pub plan: Option<Plan>,
    cancel: Arc<AtomicBool>,
    pub held: Arc<Mutex<Held>>,
}

impl SearchState {
    /// Every Window's run, under one lock: hold it only to read or restart runs.
    pub(super) fn runs(&self) -> MutexGuard<'_, HashMap<String, WindowRun>> {
        self.runs.lock().unwrap()
    }
}

/// Call after `window_view::setup`. Runs the search of every Window whose Search panel was
/// left open.
pub fn setup(app: &AppHandle) {
    let (live, changes) = mpsc::channel();
    app.manage(SearchState {
        runs: Mutex::new(HashMap::new()),
        live: live.clone(),
    });
    live::setup(app, live, changes);
    let handle = app.clone();
    // The payload does not name its Window, so every Window's plan is checked; one that did
    // not change keeps its run.
    WindowViewChanged::listen_any(app, move |_| follow_views(&handle));
    // A Project gone Missing changes no view, only the plan.
    let handle = app.clone();
    RegistryChanged::listen_any(app, move |_| follow_views(&handle));
    follow_views(app);
}

pub fn results(app: &AppHandle, label: &str) -> SearchResults {
    let state = app.state::<SearchState>();
    let runs = state.runs();
    let held = runs.get(label).map(|run| run.held.lock().unwrap());
    let (run, seq, entries, status) = match held.as_deref() {
        Some(held) => (
            held.run,
            held.seq,
            held.entries.values().cloned().collect(),
            held.status.clone(),
        ),
        None => (0, 0, Vec::new(), Status::Idle),
    };
    SearchResults {
        revision: revision::next(),
        run,
        seq,
        entries,
        status,
    }
}

fn follow_views(app: &AppHandle) {
    let registry = app.state::<RegistryState>().current();
    let views = window_view::views(app);
    let state = app.state::<SearchState>();
    let mut runs = state.runs();
    runs.retain(|label, run| {
        let open = views.iter().any(|(open, _)| open == label);
        if !open {
            run.cancel.store(true, Relaxed);
        }
        open
    });
    for (label, view) in views {
        let plan = plan(&view, &registry);
        let run = runs.entry(label.clone()).or_default();
        if run.plan == plan {
            continue;
        }
        match (&run.plan, plan) {
            (Some(wider), Some(plan)) if plan.narrows(wider) && !running(run) => {
                narrow(app, &label, run, plan)
            }
            (_, plan) => restart(app, label, run, plan),
        }
    }
}

fn running(run: &WindowRun) -> bool {
    matches!(run.held.lock().unwrap().status, Status::Running { .. })
}

/// Keeps the Window's finished results, minus what `plan` no longer searches.
fn narrow(app: &AppHandle, label: &str, run: &mut WindowRun, plan: Plan) {
    let mut held = run.held.lock().unwrap();
    let ops = held.retain(&plan);
    run.plan = Some(plan);
    patch(app, label, &mut held, ops);
}

/// What the view asks to search: nothing while the panel is closed or the query blank.
fn plan(view: &WindowView, registry: &Registry) -> Option<Plan> {
    let search = &view.search;
    if !search.open || search.query.trim().is_empty() {
        return None;
    }
    let projects = (view.shown.iter())
        .filter(|shown| match &search.scope {
            SearchScope::All => true,
            SearchScope::Project(path) => &shown.path == path,
            // The whole Project is searched, so every Worktree chip can show its count; the
            // UI shows only the scoped Worktree's results.
            SearchScope::Worktree(path) => shown.worktrees.contains(path),
        })
        .filter(|shown| registry.find(&shown.path).is_some_and(|p| !p.missing))
        .map(|shown| Scoped {
            project: shown.path.clone(),
            worktrees: shown.worktrees.clone(),
        })
        .collect();
    Some(Plan {
        query: Query {
            text: search.query.clone(),
            regex: search.regex,
            match_case: search.match_case,
            whole_word: search.whole_word,
        },
        names_only: search.names_only,
        projects,
    })
}

/// Cancels the Window's scan, sends the reset that clears its results, and starts `plan`.
pub(super) fn restart(app: &AppHandle, label: String, run: &mut WindowRun, plan: Option<Plan>) {
    run.cancel.store(true, Relaxed);
    let cancel = Arc::new(AtomicBool::new(false));
    run.cancel = cancel.clone();
    run.plan = plan.clone();
    let number = {
        let mut held = run.held.lock().unwrap();
        held.run += 1;
        held.seq = 0;
        held.entries.clear();
        let status = match plan {
            Some(_) => Status::Running { files: 0 },
            None => Status::Idle,
        };
        let ops = vec![Op::Status { status }];
        held.apply(&ops);
        send(app, &label, &held, true, ops);
        held.run
    };
    let Some(plan) = plan else {
        return;
    };
    let held = run.held.clone();
    let live = app.state::<SearchState>().live.clone();
    let app = app.clone();
    thread::spawn(move || {
        let source = WorktreeFiles(app.clone());
        engine::scan(&source, &plan, &cancel, |ops| {
            let mut held = held.lock().unwrap();
            if cancel.load(Relaxed) || held.run != number {
                return;
            }
            patch(&app, &label, &mut held, ops);
        });
        // Changes that arrived while it scanned apply now.
        let _ = live.send(live::Message::Settled);
    });
}

/// Folds `ops` into the Window's held results and sends them, unless there are none.
pub(super) fn patch(app: &AppHandle, label: &str, held: &mut Held, ops: Vec<Op>) {
    if ops.is_empty() {
        return;
    }
    held.seq += 1;
    held.apply(&ops);
    send(app, label, held, false, ops);
}

// Sent under the Window's lock, so patches leave in `seq` order.
fn send(app: &AppHandle, label: &str, held: &Held, reset: bool, ops: Vec<Op>) {
    let patch = SearchPatch {
        revision: revision::next(),
        run: held.run,
        seq: held.seq,
        reset,
        ops,
    };
    let _ = patch.emit_to(app, label);
}
