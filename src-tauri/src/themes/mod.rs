//! The Theme catalog and the `themes` resource: the Themes the pickers list and the light
//! and dark Theme chosen in Settings, fully resolved. `ThemesChanged` follows every Settings
//! change of the chosen Themes (this module listens to `SettingsChanged`).

mod catalog;

use serde::Serialize;
use specta::Type;
use std::sync::Mutex;
use tauri::{AppHandle, Manager, State};
use tauri_specta::Event;

use crate::error::CoreResult;
use crate::settings::{Settings, SettingsChanged, SettingsState};
use catalog::Catalog;
pub use catalog::{Theme, ThemeEntry, ThemeKind};

#[derive(Debug, Clone, Serialize, Type)]
pub struct Themes {
    /// Follows the Settings revision, so it rises with every change of the chosen Themes.
    pub revision: u32,
    pub entries: Vec<ThemeEntry>,
    pub light: Theme,
    pub dark: Theme,
}

/// Emitted to every Window after the chosen Themes change.
#[derive(Debug, Clone, Serialize, Type, Event)]
pub struct ThemesChanged(pub Themes);

pub struct ThemesState {
    catalog: Catalog,
    /// The (light, dark) ids last sent, so other Settings changes emit nothing.
    chosen: Mutex<(String, String)>,
}

impl ThemesState {
    fn snapshot(&self, settings: &Settings) -> Themes {
        Themes {
            revision: settings.revision,
            entries: self.catalog.entries(),
            light: self
                .catalog
                .resolve(&settings.light_theme, ThemeKind::Light),
            dark: self.catalog.resolve(&settings.dark_theme, ThemeKind::Dark),
        }
    }
}

fn chosen(settings: &Settings) -> (String, String) {
    (settings.light_theme.clone(), settings.dark_theme.clone())
}

/// Call after `settings::setup`.
pub fn setup(app: &AppHandle) {
    let settings = app.state::<SettingsState>().current();
    app.manage(ThemesState {
        catalog: Catalog::new(),
        chosen: Mutex::new(chosen(&settings)),
    });

    let handle = app.clone();
    SettingsChanged::listen_any(app, move |event| {
        let settings = event.payload.0;
        let state = handle.state::<ThemesState>();
        let next = chosen(&settings);
        {
            let mut last = state.chosen.lock().unwrap();
            if *last == next {
                return;
            }
            *last = next;
        }
        let _ = ThemesChanged(state.snapshot(&settings)).emit(&handle);
    });
}

#[tauri::command]
pub fn themes_get(
    themes: State<'_, ThemesState>,
    settings: State<'_, SettingsState>,
) -> CoreResult<Themes> {
    Ok(themes.snapshot(&settings.current()))
}
