//! The Window view: what one Window shows, kept per Window label in `window-views.json` and
//! restored on relaunch: which Projects and Worktrees it shows, what its Files tree has
//! expanded, its Tabs, its Splits, its Git panel and what its Spotlight searches. The
//! stored views are the open Windows: `lifecycle` opens, restores and closes them. Commands
//! act on the calling Window's view; `WindowViewChanged` goes to that Window only. Expanded
//! folders and open files git ignores become that Window's Followed paths in
//! `worktree_watch`. On `RegistryChanged`, Projects removed from the Registry leave every
//! view, closing their Tabs, and every view's `shown` is resolved again; each Window whose
//! view changed is told.

mod lifecycle;
mod reach;
mod view;
mod visibility;

use std::{
    path::{Path, PathBuf},
    sync::Mutex,
    thread,
};
use tauri::{AppHandle, Manager, WebviewWindow};
use tauri_specta::Event;

use crate::blocking::off_main;
use crate::error::{CoreError, CoreErrorKind, CoreResult};
use crate::git::{Against, Repository};
use crate::menu::MenuAction;
use crate::registry::{Project, Registry, RegistryChanged, RegistryState};
use crate::settings::{DiffStyle, SettingsChanged, SettingsState};
use crate::store::Store;
use crate::worktree_files;
use crate::worktree_watch::WorktreeWatchState;
pub use lifecycle::{
    Launch, OpenWindow, Windows, WindowsChanged, focus, focused, on_run_event, windows,
};
pub use reach::{Opening, Reach, open, reach};
use view::WindowViews;
pub use view::{
    OpenTarget, SearchChanges, SearchScope, SplitMode, SplitView, TabFile, WindowView,
    WindowViewChanged,
};
pub use visibility::Hideable;

pub struct WindowViewState {
    store: Store<WindowViews>,
    /// Held from reading a view to handing its Followed paths over, so an older set never
    /// lands after a newer one.
    following: Mutex<()>,
    /// The Window last focused, kept after it closes, for `reach(lastUsed)`.
    last_focused: Mutex<Option<String>>,
    /// The open Windows with their titles, as `WindowsChanged` last listed them.
    windows: Mutex<Vec<OpenWindow>>,
    /// The Settings' Diff style as last seen, to tell when a Settings change changes it.
    diff_style: Mutex<DiffStyle>,
}

/// The view of the Window `label`, resolved against the current Registry.
fn current_view(app: &AppHandle, label: &str) -> WindowView {
    let registry = app.state::<RegistryState>().current();
    (app.state::<WindowViewState>().store.current()).view(label, &registry)
}

/// Every stored view, by Window label (the open Windows), resolved against the current
/// Registry.
pub fn views(app: &AppHandle) -> Vec<(String, WindowView)> {
    let registry = app.state::<RegistryState>().current();
    let views = app.state::<WindowViewState>().store.current();
    (views.labels())
        .map(|label| (label.clone(), views.view(label, &registry)))
        .collect()
}

/// Call after `settings::setup`, `registry::setup` and `worktree_watch::setup`. Starts as
/// `launch` says (see `Launch`).
pub fn setup(app: &AppHandle, launch: Launch) -> tauri::Result<()> {
    let store = Store::open(app.path().app_config_dir()?.join("window-views.json"));
    app.manage(WindowViewState {
        store,
        following: Mutex::new(()),
        last_focused: Mutex::new(None),
        windows: Mutex::new(Vec::new()),
        diff_style: Mutex::new(app.state::<SettingsState>().current().diff_style),
    });
    let handle = app.clone();
    RegistryChanged::listen_any(app, move |event| follow_registry(&handle, &event.payload.0));
    let handle = app.clone();
    SettingsChanged::listen_any(app, move |event| {
        follow_diff_style(&handle, event.payload.0.diff_style)
    });
    lifecycle::launch(app, launch)?;
    // The Registry may have changed while the app was closed, or before the listener above.
    follow_registry(app, &app.state::<RegistryState>().current());
    Ok(())
}

/// Stores `action` in the view of the Window `label` as its `menuRequest`, for that Window
/// to act on once (a Window just opened has no listener for an event yet).
pub fn request(app: &AppHandle, label: &str, action: MenuAction) -> CoreResult<()> {
    change(app, label, |view| view.request(action)).map(drop)
}

/// Opens a new Window showing `opening` (see `Opening`) and returns its label.
#[tauri::command]
pub async fn window_open(app: AppHandle, opening: Opening) -> CoreResult<String> {
    off_main(move || reach::open(&app, opening)).await
}

/// Fronts the Window `label`.
#[tauri::command]
pub fn window_focus(app: AppHandle, label: String) -> CoreResult<()> {
    lifecycle::focus(&app, &label);
    Ok(())
}

/// The open Windows with their titles.
#[tauri::command]
pub fn windows_get(app: AppHandle) -> CoreResult<Windows> {
    Ok(lifecycle::windows(&app))
}

/// The calling Window's view. Also hands its Followed paths to `worktree_watch`, which
/// forgets them when a Window closes.
#[tauri::command]
pub fn window_view_get(app: AppHandle, window: WebviewWindow) -> CoreResult<WindowView> {
    let view = current_view(&app, window.label());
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
    if open && registered_project(&registry, &project)?.missing {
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
        let closed = (current_view(&app, window.label()).tabs)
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

/// Shows the Split at `split` as its Tab's file or its Diff, which Diff (`against`) and
/// with which Diff style (`style`: unset follows the Settings).
#[tauri::command]
pub fn window_view_split_view(
    app: AppHandle,
    window: WebviewWindow,
    split: u32,
    view: SplitView,
    against: Against,
    style: Option<DiffStyle>,
) -> CoreResult<WindowView> {
    change(&app, window.label(), |window_view| {
        window_view.set_view(split as usize, view, against, style)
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
    if let Some(worktree) = &worktree {
        registered(&app, &Hideable::Worktree(worktree.clone()))?;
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

/// Changes what the calling Window's Spotlight searches (see `Search`); a scope must name
/// a registered Project or Worktree, else `notRegistered`.
#[tauri::command]
pub fn window_view_set_search(
    app: AppHandle,
    window: WebviewWindow,
    changes: SearchChanges,
) -> CoreResult<WindowView> {
    match &changes.scope {
        Some(SearchScope::Project(path)) => {
            registered(&app, &Hideable::Project(path.clone()))?;
        }
        Some(SearchScope::Worktree(path)) => {
            registered(&app, &Hideable::Worktree(path.clone()))?;
        }
        _ => {}
    }
    change(&app, window.label(), |view| view.search.apply(changes))
}

/// Hides a Project or a Worktree in the calling Window (a registered one, else
/// `notRegistered`). Its Tabs stay, undrawn, and the Splits showing them close; hiding the
/// last shown Worktree of a Project hides the Project.
#[tauri::command]
pub fn window_view_hide(
    app: AppHandle,
    window: WebviewWindow,
    target: Hideable,
) -> CoreResult<WindowView> {
    let registry = registered(&app, &target)?;
    change(&app, window.label(), |view| {
        view.visibility.hide(&target, &registry)
    })
}

/// Shows a Project or a Worktree in the calling Window again (a registered one, else
/// `notRegistered`), with its kept Tabs. Showing a Worktree shows its Project.
#[tauri::command]
pub fn window_view_show(
    app: AppHandle,
    window: WebviewWindow,
    target: Hideable,
) -> CoreResult<WindowView> {
    let registry = registered(&app, &target)?;
    change(&app, window.label(), |view| {
        view.visibility.show(&target, &registry)
    })
}

/// Call after `registry_add` from the Window that added `project`: shows it there, but for
/// `hidden_worktrees` (Worktrees of that Project, else `notRegistered`).
#[tauri::command]
pub fn window_view_adopt(
    app: AppHandle,
    window: WebviewWindow,
    project: PathBuf,
    hidden_worktrees: Vec<PathBuf>,
) -> CoreResult<WindowView> {
    let registry = registered(&app, &Hideable::Project(project.clone()))?;
    for worktree in &hidden_worktrees {
        if registered_owner(&registry, worktree)?.path != project {
            return Err(not_registered(format!(
                "{} is not a Worktree of {}",
                worktree.display(),
                project.display()
            )));
        }
    }
    change(&app, window.label(), |view| {
        (view.visibility).adopt(&project, &hidden_worktrees, &registry)
    })
}

/// The current Registry, when it holds `target`.
fn registered(app: &AppHandle, target: &Hideable) -> CoreResult<Registry> {
    let registry = app.state::<RegistryState>().current();
    registered_in(&registry, target)?;
    Ok(registry)
}

/// `notRegistered` unless `target` is in `registry`.
fn registered_in(registry: &Registry, target: &Hideable) -> CoreResult<()> {
    match target {
        Hideable::Project(path) => registered_project(registry, path).map(drop),
        Hideable::Worktree(path) => registered_owner(registry, path).map(drop),
    }
}

/// The registered Project at `path`, else `notRegistered`.
fn registered_project<'r>(registry: &'r Registry, path: &Path) -> CoreResult<&'r Project> {
    registry
        .find(path)
        .ok_or_else(|| not_registered(format!("{} is not a registered Project", path.display())))
}

/// The registered Project `worktree` is a Worktree of, else `notRegistered`.
fn registered_owner<'r>(registry: &'r Registry, worktree: &Path) -> CoreResult<&'r Project> {
    registry.owner_of(worktree).ok_or_else(|| {
        not_registered(format!(
            "{} is not a Worktree of a registered Project",
            worktree.display()
        ))
    })
}

fn not_registered(message: String) -> CoreError {
    CoreError::new(CoreErrorKind::NotRegistered, message)
}

/// Saves a change to the view of the Window `label`, then tells only that Window.
fn change(
    app: &AppHandle,
    label: &str,
    change: impl FnOnce(&mut WindowView),
) -> CoreResult<WindowView> {
    let registry = app.state::<RegistryState>().current();
    let views = app.state::<WindowViewState>().store.update(|views| {
        views.change(label, &registry, change);
        Ok(())
    })?;
    let view = views.view(label, &registry);
    // Saved already; a Window that misses the event reads it on its next get.
    let _ = WindowViewChanged(view.clone()).emit_to(app, label);
    lifecycle::refresh(app, None);
    Ok(view)
}

/// Hands `worktree_watch` the expanded folders and open files of `worktree` that git
/// ignores. When git can't answer, the Window keeps the set it had.
fn follow(app: &AppHandle, window: &WebviewWindow, project: &Path, worktree: &Path) {
    let state = app.state::<WindowViewState>();
    let _following = state.following.lock().unwrap();
    let paths = current_view(app, window.label()).read_paths(project, worktree);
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

/// A new Diff style in the Settings clears every Split's override, in every view.
fn follow_diff_style(app: &AppHandle, diff_style: DiffStyle) {
    let state = app.state::<WindowViewState>();
    {
        let mut seen = state.diff_style.lock().unwrap();
        if *seen == diff_style {
            return;
        }
        *seen = diff_style;
    }
    let mut cleared = Vec::new();
    let Ok(views) = state.store.update(|views| {
        cleared = views.clear_styles();
        Ok(())
    }) else {
        return;
    };
    let registry = app.state::<RegistryState>().current();
    for label in cleared {
        let _ = WindowViewChanged(views.view(&label, &registry)).emit_to(app, label.as_str());
    }
}

fn follow_registry(app: &AppHandle, registry: &Registry) {
    let state = app.state::<WindowViewState>();
    // Titles name the shown Projects, which a Registry change may rename or hide.
    lifecycle::refresh(app, None);
    if state.store.current().follow_registry(registry).is_empty() {
        return;
    }
    let mut changed = Vec::new();
    let saved = state.store.update(|views| {
        changed = views.follow_registry(registry);
        Ok(())
    });
    if saved.is_err() {
        return;
    }
    for (label, view, worktrees) in changed {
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
