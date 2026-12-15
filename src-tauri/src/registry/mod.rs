//! The Registry: every Project the user added, with its last-known Worktrees. One JSON file
//! and one in-memory copy, shared by every Window; `RegistryChanged` follows every save.
//! Worktrees are refreshed on launch, on `registry_refresh`, and for one Project when
//! `worktree_watch` sees git's worktree list, a HEAD or the Project's folder change.

mod folder;
mod groups;
mod project;

use serde::{Deserialize, Serialize};
use specta::Type;
use std::{
    collections::HashMap,
    path::{Path, PathBuf},
    thread,
};
use tauri::{AppHandle, Manager, State, WebviewWindow};
use tauri_plugin_dialog::DialogExt;
use tauri_specta::Event;

use crate::blocking::off_main;
use crate::error::{CoreError, CoreErrorKind, CoreResult};
use crate::git::Worktree;
use crate::store::Store;
pub use folder::ResolvedFrom;
pub use groups::GroupId;
use groups::{Destination, TopLevelEntry};
use project::Refreshed;
pub use project::{Project, Registry};

/// A folder as it would be added; nothing is saved until `registry_add`.
#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct Candidate {
    /// The Main worktree, which becomes the Project's path.
    pub path: PathBuf,
    pub name: String,
    pub worktrees: Vec<Worktree>,
    pub resolved_from: Option<ResolvedFrom>,
}

/// A folder `register` resolved and saved.
pub struct Registration {
    /// The Project's path: its Main worktree.
    pub project: PathBuf,
    /// The Worktree the folder is in: the deepest, when one is nested in another.
    pub worktree: PathBuf,
    /// Set when the folder is not the Main worktree.
    pub resolved_from: Option<ResolvedFrom>,
}

/// Emitted to every Window after a change is saved.
#[derive(Debug, Clone, Serialize, Deserialize, Type, Event)]
pub struct RegistryChanged(pub Registry);

pub struct RegistryState(Store<Registry>);

impl RegistryState {
    pub fn current(&self) -> Registry {
        self.0.current()
    }
}

/// Which Projects a refresh asks git about.
#[derive(Debug, Clone, Copy)]
pub enum Refresh<'a> {
    All,
    Project(&'a Path),
}

pub fn setup(app: &AppHandle) -> tauri::Result<()> {
    let store = Store::open(app.path().app_config_dir()?.join("registry.json"));
    app.manage(RegistryState(store));
    let app = app.clone();
    // The UI shows the last-known Worktrees meanwhile; a failed refresh keeps them.
    thread::spawn(move || refresh(&app, Refresh::All));
    Ok(())
}

#[tauri::command]
pub fn registry_get(state: State<'_, RegistryState>) -> CoreResult<Registry> {
    Ok(state.0.current())
}

/// The native folder picker, as a sheet on the calling Window. `null` when cancelled.
#[tauri::command]
pub async fn registry_pick_folder(window: WebviewWindow) -> CoreResult<Option<PathBuf>> {
    off_main(move || {
        let picked = window
            .dialog()
            .file()
            .set_parent(&window)
            .blocking_pick_folder();
        Ok(picked.and_then(|folder| folder.into_path().ok()))
    })
    .await
}

/// Resolves a typed or picked folder to the Project it would add. Fails as `registry_add`,
/// `alreadyRegistered` included, without saving anything.
#[tauri::command]
pub async fn registry_inspect(app: AppHandle, path: String) -> CoreResult<Candidate> {
    off_main(move || {
        let found = folder::discover(&typed_folder(&path)?)?;
        let registry = app.state::<RegistryState>().0.current();
        registry.ensure_new(&found.main_worktree)?;
        Ok(Candidate {
            name: registry.name_for(&found.main_worktree),
            path: found.main_worktree,
            worktrees: found.worktrees,
            resolved_from: found.resolved_from,
        })
    })
    .await
}

/// Discovers the folder again rather than trusting an earlier `registry_inspect`.
/// `alreadyRegistered` when its Project is one already, saving nothing.
#[tauri::command]
pub async fn registry_add(app: AppHandle, path: String) -> CoreResult<Registry> {
    off_main(move || {
        let found = folder::discover(&typed_folder(&path)?)?;
        save(&app, |registry| {
            registry.add(found.main_worktree, found.worktrees)
        })
    })
    .await
}

/// Registers the Project of any folder inside a Repository (its Main worktree, a linked
/// Worktree, a subfolder), and says where in it the folder is. A Project registered already
/// is not an error: its Worktrees are refreshed from git's answer, saved only when they
/// changed. Fails as `registry_inspect` (`folderMissing`, `notARepository` — also for a
/// file —, `bareRepository`, `gitMissing`, `gitFailed`). Blocks on git: call it off the
/// main thread.
pub fn register(app: &AppHandle, folder: &Path) -> CoreResult<Registration> {
    let found = folder::discover(folder)?;
    let main = &found.main_worktree;
    let known = app.state::<RegistryState>().0.current().find(main).cloned();
    match &known {
        Some(project) if !project.missing && project.worktrees == found.worktrees => {}
        Some(_) => {
            let refreshed =
                HashMap::from([(main.clone(), Refreshed::Worktrees(found.worktrees.clone()))]);
            save(app, |registry| {
                registry.apply(&refreshed);
                Ok(())
            })?;
        }
        None => {
            save(app, |registry| {
                registry.add(main.clone(), found.worktrees.clone())
            })?;
        }
    }
    Ok(Registration::from(found))
}

impl From<folder::Discovered> for Registration {
    fn from(found: folder::Discovered) -> Self {
        Self {
            project: found.main_worktree,
            worktree: found.worktree,
            resolved_from: found.resolved_from,
        }
    }
}

/// What `register` answers for a folder whose Project is not registered, without saving it.
#[cfg(test)]
pub fn discovered(folder: &Path) -> CoreResult<Registration> {
    folder::discover(folder).map(Registration::from)
}

/// Takes the Project off the list; its files are never touched.
#[tauri::command]
pub fn registry_remove(app: AppHandle, path: PathBuf) -> CoreResult<Registry> {
    save(&app, |registry| {
        registry.remove(&path);
        Ok(())
    })
}

/// Makes a Group of `projects` (at least one), standing where the first of them is.
/// `emptyName` for a blank name; `notRegistered` for an unknown Project.
#[tauri::command]
pub fn registry_group_create(
    app: AppHandle,
    name: String,
    projects: Vec<PathBuf>,
) -> CoreResult<Registry> {
    save(&app, |registry| {
        registry.create_group(&name, &projects).map(|_| ())
    })
}

/// The name is trimmed; `emptyName` when blank.
#[tauri::command]
pub fn registry_group_rename(app: AppHandle, id: GroupId, name: String) -> CoreResult<Registry> {
    save(&app, |registry| registry.rename_group(id, &name))
}

/// Ungroups its Projects, which keep their order.
#[tauri::command]
pub fn registry_group_delete(app: AppHandle, id: GroupId) -> CoreResult<Registry> {
    save(&app, |registry| registry.delete_group(id))
}

/// Moves a Project into a Group or out to the top level (see `Destination`); a Group left
/// empty is deleted.
#[tauri::command]
pub fn registry_move_project(
    app: AppHandle,
    project: PathBuf,
    to: Destination,
) -> CoreResult<Registry> {
    save(&app, |registry| registry.move_project(&project, &to))
}

/// Moves a Group, its Projects in order, before the top-level entry `before`, or last.
#[tauri::command]
pub fn registry_move_group(
    app: AppHandle,
    id: GroupId,
    before: Option<TopLevelEntry>,
) -> CoreResult<Registry> {
    save(&app, |registry| registry.move_group(id, before.as_ref()))
}

#[tauri::command]
pub async fn registry_refresh(app: AppHandle) -> CoreResult<Registry> {
    off_main(move || refresh(&app, Refresh::All)).await
}

/// Asks git about the chosen Projects at once; one failing leaves the others' answers
/// standing. Saves (and emits) only when something changed. Blocks on git: call it off the
/// main thread.
pub fn refresh(app: &AppHandle, which: Refresh) -> CoreResult<Registry> {
    let store = &app.state::<RegistryState>().0;
    let current = store.current();
    let refreshed: HashMap<_, _> = thread::scope(|scope| {
        let workers: Vec<_> = current
            .projects
            .iter()
            .filter(|project| match which {
                Refresh::All => true,
                Refresh::Project(path) => project.path == path,
            })
            .map(|project| scope.spawn(|| (project.path.clone(), folder::refresh(&project.path))))
            .collect();
        workers
            .into_iter()
            .filter_map(|worker| {
                let (path, refreshed) = worker.join().unwrap();
                Some((path, refreshed?))
            })
            .collect()
    });

    let mut next = current.clone();
    next.apply(&refreshed);
    if next == current {
        return Ok(current);
    }
    save(app, |registry| {
        registry.apply(&refreshed);
        Ok(())
    })
}

fn save(
    app: &AppHandle,
    change: impl FnOnce(&mut Registry) -> CoreResult<()>,
) -> CoreResult<Registry> {
    let next = app.state::<RegistryState>().0.update(change)?;
    // The change is saved; a Window that misses the event still reads it on its next get.
    let _ = RegistryChanged(next.clone()).emit(app);
    Ok(next)
}

fn typed_folder(typed: &str) -> CoreResult<PathBuf> {
    let home = std::env::home_dir()
        .ok_or_else(|| CoreError::new(CoreErrorKind::Io, "the home folder is unknown"))?;
    folder::typed_folder(typed, &home)
}
