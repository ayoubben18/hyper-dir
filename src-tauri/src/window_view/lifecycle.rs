//! The native Windows, one per stored Window view: opened at launch for every stored view
//! (or one showing everything), opened by `open` with the view `reach` seeds, and closed by the user, which drops the
//! view unless it is the last Window. Closing the last never quits: the app keeps running
//! with its Dock icon hidden until a Window opens. A quit (⌘Q, the Dock, logout) terminates
//! the app without asking any Window to close, so it sends no `CloseRequested` and every
//! view survives it. `tauri-plugin-window-state` restores each Window's frame by label.

use serde::{Deserialize, Serialize};
use specta::Type;
use tauri::{
    AppHandle, LogicalPosition, LogicalSize, Manager, RunEvent, WebviewUrl, WebviewWindow,
    WebviewWindowBuilder, WindowEvent,
};
use tauri_specta::Event;

use super::WindowViewState;
use super::view::WindowView;
use crate::error::{CoreError, CoreErrorKind, CoreResult};
use crate::registry::RegistryState;
use crate::revision;
use crate::settings::{self, SettingsState};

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

/// How the app starts.
pub enum Launch {
    /// One Window per stored view, or one `everything` Window.
    Restore,
    /// Launch at login: no Window and no Dock icon; the stored views wait for the first
    /// `reach(lastUsed)`.
    AtLogin,
}

pub fn launch(app: &AppHandle, launch: Launch) -> tauri::Result<()> {
    match launch {
        Launch::Restore => restore(app),
        Launch::AtLogin => {
            show_dock_icon(app, false);
            Ok(())
        }
    }
}

/// The app outlives its last Window: the exit that follows the last close is prevented
/// (an `exit(code)` still quits), and a relaunch from Finder or Spotlight or a Dock click
/// with no Window showing reaches the last used one.
pub fn on_run_event(app: &AppHandle, event: &RunEvent) {
    match event {
        RunEvent::ExitRequested {
            code: None, api, ..
        } => api.prevent_exit(),
        #[cfg(target_os = "macos")]
        RunEvent::Reopen {
            has_visible_windows: false,
            ..
        } => {
            super::reach(app, super::Reach::LastUsed);
        }
        _ => {}
    }
}

/// Opens one Window per stored view, or one `everything` Window labelled `main`.
fn restore(app: &AppHandle) -> tauri::Result<()> {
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

/// Stores `view` for a new Window and opens it, cascaded from the focused Window.
pub fn open(app: &AppHandle, view: WindowView) -> CoreResult<String> {
    let registry = app.state::<RegistryState>().current();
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

/// Fronts the Window of the stored view `label`. The last Window keeps its view when the
/// user closes it; that Window is built again.
pub fn front(app: &AppHandle, label: &str) -> CoreResult<()> {
    if app.get_webview_window(label).is_none() {
        let registry = app.state::<RegistryState>().current();
        let title = (app.state::<WindowViewState>().store.current())
            .view(label, &registry)
            .title(&registry);
        build(app, label, &title, true).map_err(io)?;
        refresh(app, None);
    }
    focus(app, label);
    Ok(())
}

/// Fronts the last focused Window, else any open one, else reopens every stored view (as a
/// launch does) and fronts the last focused of them, else the first.
pub fn last_used(app: &AppHandle) -> CoreResult<String> {
    let state = app.state::<WindowViewState>();
    let last = state.last_focused.lock().unwrap().clone();
    let label = match last_or_first(last.as_ref(), app.webview_windows().keys()) {
        Some(label) => label,
        None => {
            restore(app).map_err(io)?;
            last_or_first(last.as_ref(), state.store.current().labels())
                .expect("restore stores a view")
        }
    };
    focus(app, &label);
    Ok(label)
}

/// `last` if it is one of `labels`, else the first of them; `None` only when there are none.
fn last_or_first<'a>(
    last: Option<&String>,
    labels: impl IntoIterator<Item = &'a String>,
) -> Option<String> {
    let mut first = None;
    for label in labels {
        if Some(label) == last {
            return Some(label.clone());
        }
        first.get_or_insert(label);
    }
    first.cloned()
}

/// The label of the focused Window, else of any open one, else of the last Window's view
/// (kept when the user closed it); `None` only before any view is stored.
pub fn frontmost(app: &AppHandle) -> Option<String> {
    focused(app)
        .map(|window| window.label().to_owned())
        .or_else(|| app.webview_windows().into_keys().next())
        .or_else(|| {
            let views = app.state::<WindowViewState>().store.current();
            views.labels().next().cloned()
        })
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
    show_dock_icon(app, !next.is_empty());
    *listed = next;
    drop(listed);
    let _ = WindowsChanged(windows(app)).emit(app);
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
    if let Some(settings) = app.try_state::<SettingsState>() {
        let _ = window.set_zoom(settings::zoom_factor(&settings.current()));
    }
    let handle = app.clone();
    let label = label.to_owned();
    window.on_window_event(move |event| match event {
        WindowEvent::Focused(true) => {
            *handle
                .state::<WindowViewState>()
                .last_focused
                .lock()
                .unwrap() = Some(label.clone());
        }
        WindowEvent::CloseRequested { .. } if handle.webview_windows().len() > 1 => {
            forget(&handle, &label);
        }
        WindowEvent::Destroyed => refresh(&handle, Some(&label)),
        _ => {}
    });
    Ok(window)
}

/// The Window that has focus; `None` when hyper-dir is not the active app.
pub fn focused(app: &AppHandle) -> Option<WebviewWindow> {
    (app.webview_windows().into_values()).find(|window| window.is_focused().unwrap_or(false))
}

/// Where a new Window goes: right of and below the focused one.
fn cascaded(app: &AppHandle) -> Option<LogicalPosition<f64>> {
    let focused = focused(app)?;
    let scale = focused.scale_factor().ok()?;
    let at = focused.outer_position().ok()?.to_logical::<f64>(scale);
    Some(LogicalPosition::new(at.x + CASCADE, at.y + CASCADE))
}

/// The Dock icon (and ⌘Tab) shows while a Window is open.
fn show_dock_icon(app: &AppHandle, shown: bool) {
    #[cfg(target_os = "macos")]
    let _ = app.set_activation_policy(if shown {
        tauri::ActivationPolicy::Regular
    } else {
        tauri::ActivationPolicy::Accessory
    });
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

#[cfg(test)]
mod tests {
    use super::*;

    fn labels(labels: &[&str]) -> Vec<String> {
        labels.iter().map(|label| label.to_string()).collect()
    }

    #[test]
    fn the_last_used_window_is_the_last_focused_while_it_is_there_else_the_first() {
        let last = "w2".to_owned();
        let open = labels(&["main", "w2", "w3"]);
        assert_eq!(last_or_first(Some(&last), &open).as_deref(), Some("w2"));

        let without_it = labels(&["main", "w3"]);
        assert_eq!(
            last_or_first(Some(&last), &without_it).as_deref(),
            Some("main")
        );
        assert_eq!(last_or_first(None, &without_it).as_deref(), Some("main"));
        assert_eq!(last_or_first(Some(&last), &[]), None);
    }
}
