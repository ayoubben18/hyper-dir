//! The Theme catalog and the `themes` resource: the Themes the pickers list and the light
//! and dark Theme chosen in Settings, fully resolved. `ThemesChanged` follows every Settings
//! change of the chosen Themes (this module listens to `SettingsChanged`) and every change in
//! the themes folder (`<app data dir>/themes`, watched).

mod catalog;
mod file;
mod fonts;

use notify_debouncer_full::{
    DebounceEventResult, Debouncer, RecommendedCache, new_debouncer,
    notify::{RecommendedWatcher, RecursiveMode},
};
use serde::Serialize;
use specta::Type;
use std::{path::Path, sync::Mutex, time::Duration};
use tauri::{AppHandle, Manager, State};
use tauri_plugin_opener::OpenerExt;
use tauri_specta::Event;

use crate::error::{CoreError, CoreErrorKind, CoreResult};
use crate::settings::{SettingsChanged, SettingsState};
use catalog::Catalog;
pub use catalog::{BUILTIN_DARK, BUILTIN_LIGHT, Theme, ThemeEntry, ThemeKind};

#[derive(Debug, Clone, Serialize, Type)]
pub struct Themes {
    /// Rises with every `ThemesChanged`; the UI drops any payload older than the one it holds.
    pub revision: u32,
    pub entries: Vec<ThemeEntry>,
    pub light: Theme,
    pub dark: Theme,
}

/// Emitted to every Window after the chosen Themes or a Theme file change.
#[derive(Debug, Clone, Serialize, Type, Event)]
pub struct ThemesChanged(pub Themes);

pub struct ThemesState(Mutex<Current>);

struct Current {
    catalog: Catalog,
    /// The chosen ids, as last read from Settings.
    light: String,
    dark: String,
    revision: u32,
}

impl Current {
    fn snapshot(&self) -> Themes {
        Themes {
            revision: self.revision,
            entries: self.catalog.entries(&self.light, &self.dark),
            light: self.resolve(ThemeKind::Light),
            dark: self.resolve(ThemeKind::Dark),
        }
    }

    fn resolve(&self, kind: ThemeKind) -> Theme {
        let id = match kind {
            ThemeKind::Light => &self.light,
            ThemeKind::Dark => &self.dark,
        };
        self.catalog.resolve(id, kind)
    }
}

/// Keeps the folder watched for as long as the app runs.
struct ThemesWatcher(#[allow(dead_code)] Debouncer<RecommendedWatcher, RecommendedCache>);

/// Call after `settings::setup`.
pub fn setup(app: &AppHandle) -> tauri::Result<()> {
    let settings = app.state::<SettingsState>().current();
    let catalog = Catalog::open(app.path().app_data_dir()?.join("themes"));
    let folder = catalog.folder().to_owned();
    app.manage(ThemesState(Mutex::new(Current {
        catalog,
        light: settings.light_theme,
        dark: settings.dark_theme,
        revision: 0,
    })));

    let handle = app.clone();
    SettingsChanged::listen_any(app, move |event| {
        let settings = event.payload.0;
        change(&handle, |current| {
            if (current.light == settings.light_theme) && (current.dark == settings.dark_theme) {
                return false;
            }
            current.light = settings.light_theme;
            current.dark = settings.dark_theme;
            true
        });
    });

    // Without a watcher the app still runs; Theme files are then read only at launch.
    if let Ok(watcher) = watch(app, &folder) {
        app.manage(ThemesWatcher(watcher));
    }
    Ok(())
}

/// Debounced, so an editor's save (temp file, rename) reloads once.
fn watch(
    app: &AppHandle,
    folder: &Path,
) -> notify_debouncer_full::notify::Result<Debouncer<RecommendedWatcher, RecommendedCache>> {
    let handle = app.clone();
    let mut debouncer = new_debouncer(
        Duration::from_millis(200),
        None,
        move |result: DebounceEventResult| {
            if matches!(&result, Ok(events) if events.is_empty()) {
                return;
            }
            change(&handle, |current| {
                current.catalog.reload();
                true
            });
        },
    )?;
    debouncer.watch(folder, RecursiveMode::NonRecursive)?;
    Ok(debouncer)
}

/// Applies `change`; when it reports a change, bumps the revision and emits the new state.
fn change(app: &AppHandle, change: impl FnOnce(&mut Current) -> bool) {
    let themes = {
        let state = app.state::<ThemesState>();
        let mut current = state.0.lock().unwrap();
        if !change(&mut current) {
            return;
        }
        current.revision += 1;
        current.snapshot()
    };
    let _ = ThemesChanged(themes).emit(app);
}

#[tauri::command]
pub fn themes_get(state: State<'_, ThemesState>) -> CoreResult<Themes> {
    Ok(state.0.lock().unwrap().snapshot())
}

/// Writes the Theme of `kind` now shown, every key, to a new file in the themes folder and
/// reveals it in Finder. The watcher then lists it; nothing is chosen.
#[tauri::command]
pub fn theme_create_from_current(
    app: AppHandle,
    state: State<'_, ThemesState>,
    kind: ThemeKind,
) -> CoreResult<()> {
    let path = {
        let current = state.0.lock().unwrap();
        current.catalog.create_from(&current.resolve(kind))?
    };
    app.opener().reveal_item_in_dir(path).map_err(opener_error)
}

#[tauri::command]
pub fn themes_open_folder(app: AppHandle, state: State<'_, ThemesState>) -> CoreResult<()> {
    let folder = state.0.lock().unwrap().catalog.folder().to_owned();
    app.opener()
        .open_path(folder.to_string_lossy(), None::<&str>)
        .map_err(opener_error)
}

fn opener_error(error: tauri_plugin_opener::Error) -> CoreError {
    CoreError::new(CoreErrorKind::Io, error.to_string())
}
