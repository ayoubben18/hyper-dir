//! The native Windows, one per stored Window view: opened at launch for every stored view
//! (or one showing everything), opened by `open`, and closed by the user, which drops the
//! view unless it is the last Window. A quit (⌘Q, the Dock, logout) terminates the app
//! without asking any Window to close, so it sends no `CloseRequested` and every view
//! survives it. `tauri-plugin-window-state` restores each Window's frame by label.

use serde::{Deserialize, Serialize};
use specta::Type;
use std::path::PathBuf;
use tauri::{
    AppHandle, LogicalPosition, LogicalSize, Manager, WebviewUrl, WebviewWindow,
    WebviewWindowBuilder, WindowEvent,
};
use tauri_specta::Event;

use super::view::{OpenTarget, Place, WindowView};
use super::visibility::{Hideable, Visibility};
use super::{WindowViewState, not_registered, registered};
use crate::error::{CoreError, CoreErrorKind, CoreResult};
use crate::registry::{Registry, RegistryState};
use crate::revision;
use crate::worktree_files;

/// What a new Window shows.
#[derive(Debug, Clone, Deserialize, Type)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum Opening {
    /// Every Project; newcomers show.
    Everything,
    /// One Project with all its Worktrees.
    Project { path: PathBuf },
    /// One Worktree of a Project.
    Worktree { path: PathBuf },
    /// One Worktree, with `folder` (relative) expanded in its tree.
    Folder { worktree: PathBuf, folder: PathBuf },
    /// One Worktree, with the file (relative) as a kept Tab.
    File { worktree: PathBuf, path: PathBuf },
    /// Several Projects, each with all its Worktrees.
    Group { paths: Vec<PathBuf> },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
pub struct OpenWindow {
    pub label: String,
    /// The native title: what the Window shows.
    pub title: String,
}

/// The open Windows, by label.
#[derive(Debug, Clone, Serialize, Deserialize, Type)]
pub struct Windows {
    pub revision: u32,
    pub windows: Vec<OpenWindow>,
}

/// Emitted to every Window when a Window opens, closes or changes its title.
#[derive(Debug, Clone, Serialize, Deserialize, Type, Event)]
pub struct WindowsChanged(pub Windows);

const SIZE: LogicalSize<f64> = LogicalSize::new(1280.0, 800.0);
/// How far a new Window sits from the focused one, right and down.
const CASCADE: f64 = 24.0;

/// Opens one Window per stored view, or one `everything` Window labelled `main`.
pub fn restore(app: &AppHandle) -> tauri::Result<()> {
    let state = app.state::<WindowViewState>();
    let registry = app.state::<RegistryState>().current();
    let mut views = state.store.current();
    if views.labels().next().is_none() {
        views = (state.store)
            .update(|views| {
                views.insert("main", WindowView::default(), &registry);
                Ok(())
            })
            .map_err(|error| std::io::Error::other(error.message))?;
    }
    for label in views.labels() {
        let title = views.view(label, &registry).title(&registry);
        build(app, label, &title, true)?;
    }
    refresh(app, None);
    Ok(())
}

/// Makes a Window view for `opening` and its Window, cascaded from the focused Window.
/// Paths are checked against the Registry (`notRegistered`); a file or folder is confined
/// to its Worktree first.
pub fn open(app: &AppHandle, opening: Opening) -> CoreResult<String> {
    let registry = app.state::<RegistryState>().current();
    let view = seeded(app, &registry, opening)?;
    let state = app.state::<WindowViewState>();
    // A Window still closing has dropped its view but keeps its label a moment longer.
    let open: Vec<String> = app.webview_windows().into_keys().collect();
    let mut label = String::new();
    state.store.update(|views| {
        label = views.unused_label(&open);
        views.insert(&label, view, &registry);
        Ok(())
    })?;
    let title = (state.store.current().view(&label, &registry)).title(&registry);
    let at = cascaded(app);
    let window = match build(app, &label, &title, false) {
        Ok(window) => window,
        Err(error) => {
            forget(app, &label);
            return Err(io(error));
        }
    };
    // Runs after the window-state plugin restored the frame a closed Window of the same
    // label left behind, so a new Window always opens at its cascade.
    let placed = window.clone();
    let _ = window.run_on_main_thread(move || {
        if placed.is_fullscreen().unwrap_or(false) {
            let _ = placed.set_fullscreen(false);
        }
        if placed.is_maximized().unwrap_or(false) {
            let _ = placed.unmaximize();
        }
        let _ = placed.set_size(SIZE);
        if let Some(at) = at {
            let _ = placed.set_position(at);
        }
        let _ = placed.show();
        let _ = placed.set_focus();
    });
    refresh(app, None);
    Ok(label)
}

/// Fronts the Window `label`; one already closed is ignored.
pub fn focus(app: &AppHandle, label: &str) {
    if let Some(window) = app.get_webview_window(label) {
        let _ = window.unminimize();
        let _ = window.show();
        let _ = window.set_focus();
    }
}

/// The open Windows as last listed.
pub fn windows(app: &AppHandle) -> Windows {
    Windows {
        revision: revision::next(),
        windows: app
            .state::<WindowViewState>()
            .windows
            .lock()
            .unwrap()
            .clone(),
    }
}

/// Lists the open Windows (but `gone`, a Window being destroyed) with their titles again.
/// When the list changed, sets the titles that changed and emits `WindowsChanged`.
pub fn refresh(app: &AppHandle, gone: Option<&str>) {
    let registry = app.state::<RegistryState>().current();
    let state = app.state::<WindowViewState>();
    let views = state.store.current();
    let mut open: Vec<(WebviewWindow, OpenWindow)> = (app.webview_windows().into_iter())
        .filter(|(label, _)| Some(label.as_str()) != gone)
        .map(|(label, window)| {
            let title = views.view(&label, &registry).title(&registry);
            (window, OpenWindow { label, title })
        })
        .collect();
    open.sort_by(|(_, a), (_, b)| a.label.cmp(&b.label));
    let mut listed = state.windows.lock().unwrap();
    let next: Vec<OpenWindow> = open.iter().map(|(_, listed)| listed.clone()).collect();
    if *listed == next {
        return;
    }
    for (window, now) in &open {
        if !listed.contains(now) {
            let _ = window.set_title(&now.title);
        }
    }
    *listed = next;
    drop(listed);
    let _ = WindowsChanged(windows(app)).emit(app);
}

/// The view a new Window starts from.
fn seeded(app: &AppHandle, registry: &Registry, opening: Opening) -> CoreResult<WindowView> {
    let mut view = WindowView::default();
    match opening {
        Opening::Everything => {}
        Opening::Project { path } => {
            registered(app, &Hideable::Project(path.clone()))?;
            view.visibility = Visibility::only_projects([path]);
        }
        Opening::Group { paths } => {
            if paths.is_empty() {
                return Err(not_registered("a group names at least one Project".into()));
            }
            for path in &paths {
                registered(app, &Hideable::Project(path.clone()))?;
            }
            view.visibility = Visibility::only_projects(paths);
        }
        Opening::Worktree { path } => {
            let Some(project) = registry.owner_of(&path) else {
                return Err(not_registered(format!(
                    "{} is not a Worktree of a registered Project",
                    path.display()
                )));
            };
            view.visibility = Visibility::only_worktree(project.path.clone(), path);
        }
        Opening::Folder { worktree, folder } => {
            let confined = worktree_files::confine(app, &worktree, &folder)?;
            let project = confined.project().to_owned();
            view.visibility = Visibility::only_worktree(project.clone(), worktree.clone());
            let expanded = view.projects.entry(project).or_default();
            expanded.open = true;
            // `ancestors` ends with `""`, the Worktree's own row.
            (expanded.folders.entry(worktree).or_default())
                .extend(confined.relative().ancestors().map(PathBuf::from));
        }
        Opening::File { worktree, path } => {
            let confined = worktree_files::confine(app, &worktree, &path)?;
            let project = confined.project().to_owned();
            view.visibility = Visibility::only_worktree(project.clone(), worktree.clone());
            let target = OpenTarget {
                worktree,
                path: confined.relative().to_owned(),
                line: None,
                place: Place::Here,
                keep: true,
                view: None,
                against: None,
            };
            view.open(project, target);
        }
    }
    Ok(view)
}

/// The only place a native Window is built. A restored Window shows at once, its frame
/// restored by the window-state plugin; a new one stays hidden until `open` places it.
fn build(app: &AppHandle, label: &str, title: &str, visible: bool) -> tauri::Result<WebviewWindow> {
    let builder = WebviewWindowBuilder::new(app, label, WebviewUrl::default())
        .title(title)
        .inner_size(SIZE.width, SIZE.height)
        .min_inner_size(720.0, 480.0)
        .visible(visible);
    #[cfg(target_os = "macos")]
    let builder = builder
        .title_bar_style(tauri::TitleBarStyle::Overlay)
        .hidden_title(true)
        .traffic_light_position(LogicalPosition::new(14.0, 22.0));
    let window = builder.build()?;
    let handle = app.clone();
    let closing = label.to_owned();
    window.on_window_event(move |event| match event {
        WindowEvent::CloseRequested { .. } if handle.webview_windows().len() > 1 => {
            forget(&handle, &closing);
        }
        WindowEvent::Destroyed => refresh(&handle, Some(&closing)),
        _ => {}
    });
    Ok(window)
}

/// Where a new Window goes: right of and below the focused one.
fn cascaded(app: &AppHandle) -> Option<LogicalPosition<f64>> {
    let focused = (app.webview_windows().into_values())
        .find(|window| window.is_focused().unwrap_or(false))?;
    let scale = focused.scale_factor().ok()?;
    let at = focused.outer_position().ok()?.to_logical::<f64>(scale);
    Some(LogicalPosition::new(at.x + CASCADE, at.y + CASCADE))
}

fn forget(app: &AppHandle, label: &str) {
    let _ = (app.state::<WindowViewState>().store).update(|views| {
        views.remove(label);
        Ok(())
    });
}

fn io(error: tauri::Error) -> CoreError {
    CoreError::new(CoreErrorKind::Io, error.to_string())
}
