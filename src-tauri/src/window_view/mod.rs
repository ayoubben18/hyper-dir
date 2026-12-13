//! The Window view: what one Window shows, kept per Window label in `window-views.json` and
//! restored on relaunch: what its Files tree has expanded, its Tabs, its Splits and its Git
//! panel. Commands
//! act on the calling Window's view; `WindowViewChanged` goes to that Window only. Expanded
//! folders and open files git ignores become that Window's Followed paths in
//! `worktree_watch`. Projects removed from the Registry leave every view, closing their Tabs,
//! and a Git panel lets go of a Worktree that left (this module listens to `RegistryChanged`).

mod view;

use std::{
    path::{Path, PathBuf},
    sync::Mutex,
    thread,
};
use tauri::{AppHandle, Manager, State, WebviewWindow};
use tauri_specta::Event;

use crate::blocking::off_main;
use crate::error::{CoreError, CoreErrorKind, CoreResult};
use crate::git::Repository;
use crate::registry::{Registry, RegistryChanged, RegistryState};
use crate::store::Store;
use crate::worktree_files;
use crate::worktree_watch::WorktreeWatchState;
use view::WindowViews;
pub use view::{OpenTarget, SplitMode, TabFile, WindowView, WindowViewChanged};

pub struct WindowViewState {
    store: Store<WindowViews>,
    /// Held from reading a view to handing its Followed paths over, so an older set never
    /// lands after a newer one.
    following: Mutex<()>,
}

impl WindowViewState {
    fn view(&self, label: &str) -> WindowView {
        self.store.current().view(label)
    }
}

/// Call after `registry::setup` and `worktree_watch::setup`.
pub fn setup(app: &AppHandle) -> tauri::Result<()> {
    let store = Store::open(app.path().app_config_dir()?.join("window-views.json"));
    app.manage(WindowViewState {
        store,
        following: Mutex::new(()),
    });
    let handle = app.clone();
    RegistryChanged::listen_any(app, move |event| drop_removed(&handle, &event.payload.0));
    Ok(())
}

/// The calling Window's view. Also hands its Followed paths to `worktree_watch`, which
/// forgets them when a Window closes.
#[tauri::command]
pub fn window_view_get(
    app: AppHandle,
    window: WebviewWindow,
    state: State<'_, WindowViewState>,
) -> CoreResult<WindowView> {
    let view = state.view(window.label());
    let worktrees = view.worktrees();
    // git answers which folders are ignored; the tree need not wait for it.
    thread::spawn(move || {
        for (project, worktree) in worktrees {
            follow(&app, &window, &project, &worktree);
        }
    });
    Ok(view)
}

/// Expands or collapses a Project's row in the calling Window's tree. A Missing project
/// does not expand (`folderMissing`).
#[tauri::command]
pub fn window_view_expand_project(
    app: AppHandle,
    window: WebviewWindow,
    project: PathBuf,
    open: bool,
) -> CoreResult<WindowView> {
    let registry = app.state::<RegistryState>().current();
    let found = registry.find(&project).ok_or_else(|| {
        CoreError::new(
            CoreErrorKind::NotRegistered,
            format!("{} is not a registered Project", project.display()),
        )
    })?;
    if open && found.missing {
        return Err(CoreError::new(
            CoreErrorKind::FolderMissing,
            format!("{} does not exist", project.display()),
        ));
    }
    change(&app, window.label(), |view| {
        view.projects.entry(project).or_default().open = open;
    })
}

/// Expands or collapses `folder` (relative to `worktree`; `""` is the Worktree's own row) in
/// the calling Window's tree. An expanded folder git ignores is followed.
#[tauri::command]
pub async fn window_view_expand(
    app: AppHandle,
    window: WebviewWindow,
    worktree: PathBuf,
    folder: PathBuf,
    open: bool,
) -> CoreResult<WindowView> {
    off_main(move || {
        let confined = worktree_files::confine(&app, &worktree, &folder)?;
        let project = confined.project().to_owned();
        let view = change(&app, window.label(), |view| {
            let project = view.projects.entry(project.clone()).or_default();
            let folders = project.folders.entry(worktree.clone()).or_default();
            if open {
                folders.insert(folder);
            } else {
                folders.remove(&folder);
            }
        })?;
        follow(&app, &window, &project, &worktree);
        Ok(view)
    })
    .await
}

/// Shows a file of a registered Worktree in the calling Window (see `WindowView::open`).
/// The path is confined first; the Tab keeps it with symlinks resolved. An ignored file
/// becomes a Followed path.
#[tauri::command]
pub async fn window_view_open(
    app: AppHandle,
    window: WebviewWindow,
    mut target: OpenTarget,
) -> CoreResult<WindowView> {
    off_main(move || {
        let confined = worktree_files::confine(&app, &target.worktree, &target.path)?;
        let project = confined.project().to_owned();
        let worktree = target.worktree.clone();
        target.path = confined.relative().to_owned();
        let view = change(&app, window.label(), |view| {
            view.open(project.clone(), target)
        })?;
        follow(&app, &window, &project, &worktree);
        Ok(view)
    })
    .await
}

/// Keeps the Tab: it stops being the Preview tab.
#[tauri::command]
pub fn window_view_keep(
    app: AppHandle,
    window: WebviewWindow,
    file: TabFile,
) -> CoreResult<WindowView> {
    change(&app, window.label(), |view| view.keep(&file))
}

/// Closes the Tab, and its Split when more than one is open.
#[tauri::command]
pub async fn window_view_close_tab(
    app: AppHandle,
    window: WebviewWindow,
    file: TabFile,
) -> CoreResult<WindowView> {
    off_main(move || {
        let closed = (app.state::<WindowViewState>().view(window.label()).tabs)
            .into_iter()
            .find(|tab| tab.file == file);
        let view = change(&app, window.label(), |view| view.close_tab(&file))?;
        if let Some(tab) = closed {
            follow(&app, &window, &tab.project, &tab.file.worktree);
        }
        Ok(view)
    })
    .await
}

/// Adds an empty Split right of the focused one (at most three) and focuses it.
#[tauri::command]
pub fn window_view_split(app: AppHandle, window: WebviewWindow) -> CoreResult<WindowView> {
    change(&app, window.label(), WindowView::split)
}

/// Closes the Split at `split` (from 0, left to right) unless it is the only one.
#[tauri::command]
pub fn window_view_close_split(
    app: AppHandle,
    window: WebviewWindow,
    split: u32,
) -> CoreResult<WindowView> {
    change(&app, window.label(), |view| {
        view.close_split(split as usize)
    })
}

#[tauri::command]
pub fn window_view_focus(
    app: AppHandle,
    window: WebviewWindow,
    split: u32,
) -> CoreResult<WindowView> {
    change(&app, window.label(), |view| view.focus(split as usize))
}

/// Saves the first line in view (from 1) of the Split at `split`; the UI debounces it.
#[tauri::command]
pub fn window_view_scrolled(
    app: AppHandle,
    window: WebviewWindow,
    split: u32,
    top: u32,
) -> CoreResult<WindowView> {
    change(&app, window.label(), |view| {
        view.scrolled(split as usize, top)
    })
}

/// Shows the Markdown file in the Split at `split` rendered or as source.
#[tauri::command]
pub fn window_view_set_mode(
    app: AppHandle,
    window: WebviewWindow,
    split: u32,
    mode: SplitMode,
) -> CoreResult<WindowView> {
    change(&app, window.label(), |view| {
        view.set_mode(split as usize, mode)
    })
}

/// Opens or closes the calling Window's Git panel, and points it at `worktree` (a Worktree
/// of a registered Project, else `notRegistered`). An absent argument keeps its value.
#[tauri::command]
pub fn window_view_git(
    app: AppHandle,
    window: WebviewWindow,
    open: Option<bool>,
    worktree: Option<PathBuf>,
) -> CoreResult<WindowView> {
    if let Some(worktree) = &worktree
        && app
            .state::<RegistryState>()
            .current()
            .owner_of(worktree)
            .is_none()
    {
        return Err(CoreError::new(
            CoreErrorKind::NotRegistered,
            format!(
                "{} is not a Worktree of a registered Project",
                worktree.display()
            ),
        ));
    }
    change(&app, window.label(), |view| {
        if let Some(open) = open {
            view.git.open = open;
        }
        if worktree.is_some() {
            view.git.worktree = worktree;
        }
    })
}

/// Saves a change to the view of the Window `label`, then tells only that Window.
fn change(
    app: &AppHandle,
    label: &str,
    change: impl FnOnce(&mut WindowView),
) -> CoreResult<WindowView> {
    let views = app.state::<WindowViewState>().store.update(|views| {
        views.change(label, change);
        Ok(())
    })?;
    let view = views.view(label);
    // Saved already; a Window that misses the event reads it on its next get.
    let _ = WindowViewChanged(view.clone()).emit_to(app, label);
    Ok(view)
}

/// Hands `worktree_watch` the expanded folders and open files of `worktree` that git
/// ignores. When git can't answer, the Window keeps the set it had.
fn follow(app: &AppHandle, window: &WebviewWindow, project: &Path, worktree: &Path) {
    let state = app.state::<WindowViewState>();
    let _following = state.following.lock().unwrap();
    let paths = state.view(window.label()).read_paths(project, worktree);
    let ignored = if paths.is_empty() {
        Ok(Vec::new())
    } else {
        Repository::discover(project).and_then(|repository| repository.ignored(worktree, &paths))
    };
    if let Ok(ignored) = ignored {
        app.state::<WorktreeWatchState>()
            .follow(window, worktree, ignored);
    }
}

fn drop_removed(app: &AppHandle, registry: &Registry) {
    let state = app.state::<WindowViewState>();
    let removed = |project: &Path| registry.find(project).is_none();
    let gone = |worktree: &Path| registry.owner_of(worktree).is_none();
    if !state.store.current().holds_any(removed, gone) {
        return;
    }
    let mut dropped = Vec::new();
    let saved = state.store.update(|views| {
        dropped = views.forget(removed, gone);
        Ok(())
    });
    if saved.is_err() {
        return;
    }
    for (label, view, worktrees) in dropped {
        let _ = WindowViewChanged(view).emit_to(app, label.as_str());
        let Some(window) = app.get_webview_window(&label) else {
            continue;
        };
        for worktree in worktrees {
            app.state::<WorktreeWatchState>()
                .follow(&window, &worktree, Vec::new());
        }
    }
}
