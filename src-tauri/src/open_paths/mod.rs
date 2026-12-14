//! Paths opened from outside the app: `hd`, the Finder Quick Action, Finder's Open With and
//! a drop on the Dock icon all reach the app as macOS's open-documents request, which Tauri
//! delivers as `RunEvent::Opened`, at a cold launch too. Each path is registered (a file
//! through its folder) and shown through `window_view::reach`; a path the Registry refuses
//! goes to a Window's add card instead, whose own inspection says why. Nothing returns to
//! the caller.

use std::{
    collections::HashSet,
    fs,
    path::{Path, PathBuf},
    sync::Mutex,
};
use tauri::{AppHandle, Manager, Url};

use crate::registry::{self, Registration, ResolvedFrom};
use crate::window_view::{self, Opening, Reach};

pub struct OpenPathsState {
    /// Paths delivered before `setup` ran; `None` once it has.
    early: Mutex<Option<Vec<PathBuf>>>,
    /// One delivery at a time, so two for the same target never open two Windows.
    opening: Mutex<()>,
}

impl Default for OpenPathsState {
    fn default() -> Self {
        Self {
            early: Mutex::new(Some(Vec::new())),
            opening: Mutex::new(()),
        }
    }
}

/// Call from the run loop on `RunEvent::Opened`. Only `file://` URLs are paths; others are
/// ignored. Before `setup` the paths wait; after, they open on a blocking thread.
pub fn opened(app: &AppHandle, urls: Vec<Url>) {
    let paths: Vec<PathBuf> = (urls.iter())
        .filter(|url| url.scheme() == "file")
        .filter_map(|url| url.to_file_path().ok())
        .collect();
    if paths.is_empty() {
        return;
    }
    if let Some(early) = app.state::<OpenPathsState>().early.lock().unwrap().as_mut() {
        early.extend(paths);
        return;
    }
    spawn(app, paths);
}

/// Call last in setup, once `window_view::setup` has opened the stored Windows: opens the
/// paths delivered meanwhile.
pub fn setup(app: &AppHandle) {
    let early = app.state::<OpenPathsState>().early.lock().unwrap().take();
    if let Some(paths) = early.filter(|paths| !paths.is_empty()) {
        spawn(app, paths);
    }
}

fn spawn(app: &AppHandle, paths: Vec<PathBuf>) {
    let app = app.clone();
    tauri::async_runtime::spawn_blocking(move || open(&app, paths));
}

/// Several paths that are all Projects open as one `group` Window; otherwise each path is
/// reached on its own. Refusals go to a Window's add card last, so that card is in front;
/// the rest still open.
fn open(app: &AppHandle, paths: Vec<PathBuf>) {
    let state = app.state::<OpenPathsState>();
    let _one_at_a_time = state.opening.lock().unwrap();
    let (mut openings, mut refused) = (Vec::new(), Vec::new());
    for path in paths {
        match opening_for(app, &path) {
            Ok(opening) => openings.push(opening),
            Err(folder) => refused.push(folder),
        }
    }
    // Nothing returns to the caller, so a failure here has nobody to tell: a target `reach`
    // refuses after registering (the Project removed meanwhile, a path under `.git`), or a
    // Window that could not be built.
    for opening in grouped(openings) {
        let _ = window_view::reach(app, Reach::Show(opening));
    }
    for folder in refused {
        let _ = window_view::reach(app, Reach::AddProject { folder });
    }
}

/// What a Window shows for `path`, after registering its Project. `Err` names the folder
/// the add card inspects: the path's folder (its parent, for a file), or the path itself
/// when it does not exist.
fn opening_for(app: &AppHandle, path: &Path) -> Result<Opening, PathBuf> {
    let path = fs::canonicalize(path).map_err(|_| path.to_owned())?;
    if path.is_dir() {
        let registration = registry::register(app, &path).map_err(|_| path.clone())?;
        return Ok(folder_opening(registration));
    }
    let folder = path.parent().unwrap_or(&path).to_owned();
    let registration = registry::register(app, &folder).map_err(|_| folder.clone())?;
    Ok(Opening::File {
        worktree: registration.worktree,
        path,
    })
}

fn folder_opening(registration: Registration) -> Opening {
    match registration.resolved_from {
        None => Opening::Project {
            path: registration.project,
        },
        Some(ResolvedFrom::LinkedWorktree { folder }) => Opening::Worktree { path: folder },
        Some(ResolvedFrom::Subfolder { folder }) => Opening::Folder {
            worktree: registration.worktree,
            folder,
        },
    }
}

/// Two or more Projects become one `group` (each named once); any other mix stays apart.
fn grouped(openings: Vec<Opening>) -> Vec<Opening> {
    let all_projects = openings.len() > 1
        && (openings.iter()).all(|opening| matches!(opening, Opening::Project { .. }));
    if !all_projects {
        return openings;
    }
    let mut seen = HashSet::new();
    let paths = (openings.into_iter())
        .filter_map(|opening| match opening {
            Opening::Project { path } => Some(path),
            _ => None,
        })
        .filter(|path| seen.insert(path.clone()))
        .collect();
    vec![Opening::Group { paths }]
}
