//! The menu bar icon and its menu: Search All Projects, New Window, the open Windows (or
//! Reopen last window), Settings…, Quit hyper-dir. Rebuilt when the Windows or the hotkey
//! change.

use tauri::image::Image;
use tauri::menu::{Menu, MenuBuilder, MenuEvent, MenuItemBuilder};
use tauri::tray::TrayIconBuilder;
use tauri::{AppHandle, Wry};

use super::{ask_last_used, toggle_search};
use crate::menu::MenuAction;
use crate::window_view::{self, OpenWindow, Opening, Reach};

const TRAY: &str = "always-on";
const ICON: &[u8] = include_bytes!("../../icons/tray.png");

/// A menu bar item. Its menu id starts `tray:` and is never an action's JSON, so the app
/// menu's handler (which sees every menu event) passes over it.
#[derive(Debug, Clone, PartialEq)]
enum TrayAction {
    Search,
    NewWindow,
    Focus(String),
    ReopenLast,
    Settings,
    Quit,
}

impl TrayAction {
    fn id(&self) -> String {
        match self {
            Self::Search => "tray:search".into(),
            Self::NewWindow => "tray:new-window".into(),
            Self::Focus(label) => format!("tray:window:{label}"),
            Self::ReopenLast => "tray:reopen".into(),
            Self::Settings => "tray:settings".into(),
            Self::Quit => "tray:quit".into(),
        }
    }

    fn of(id: &str) -> Option<Self> {
        Some(match id.strip_prefix("tray:")? {
            "search" => Self::Search,
            "new-window" => Self::NewWindow,
            "reopen" => Self::ReopenLast,
            "settings" => Self::Settings,
            "quit" => Self::Quit,
            other => Self::Focus(other.strip_prefix("window:")?.to_owned()),
        })
    }
}

/// The menu's Window section: each open Window by its title, else Reopen last window.
fn window_items(windows: &[OpenWindow]) -> Vec<(TrayAction, String)> {
    if windows.is_empty() {
        return vec![(TrayAction::ReopenLast, "Reopen last window".into())];
    }
    (windows.iter())
        .map(|window| {
            (
                TrayAction::Focus(window.label.clone()),
                window.title.clone(),
            )
        })
        .collect()
}

pub fn build(app: &AppHandle, windows: &[OpenWindow], hotkey: Option<&str>) -> tauri::Result<()> {
    TrayIconBuilder::with_id(TRAY)
        .icon_templated(Image::from_bytes(ICON)?)
        .tooltip("hyper-dir")
        .show_menu_on_left_click(true)
        .menu(&menu(app, windows, hotkey)?)
        .on_menu_event(on_event)
        .build(app)?;
    Ok(())
}

pub fn rebuild(app: &AppHandle, windows: &[OpenWindow], hotkey: Option<&str>) {
    let (Some(tray), Ok(menu)) = (app.tray_by_id(TRAY), menu(app, windows, hotkey)) else {
        return;
    };
    let _ = tray.set_menu(Some(menu));
}

fn menu(app: &AppHandle, windows: &[OpenWindow], hotkey: Option<&str>) -> tauri::Result<Menu<Wry>> {
    let search = |hotkey: Option<&str>| {
        let item = MenuItemBuilder::with_id(TrayAction::Search.id(), "Search All Projects");
        match hotkey {
            Some(hotkey) => item.accelerator(hotkey),
            None => item,
        }
        .build(app)
    };
    // The accelerator is only text here: the hotkey works without the menu. A combination
    // the menu's own syntax rejects shows none.
    let search = search(hotkey).or_else(|_| search(None))?;
    let mut menu = MenuBuilder::new(app)
        .item(&search)
        .text(TrayAction::NewWindow.id(), "New Window")
        .separator();
    for (action, title) in window_items(windows) {
        menu = menu.text(action.id(), title);
    }
    menu.separator()
        .text(TrayAction::Settings.id(), "Settings…")
        .separator()
        .text(TrayAction::Quit.id(), "Quit hyper-dir")
        .build()
}

// Runs on the main thread; whatever may build a Window goes off it.
fn on_event(app: &AppHandle, event: MenuEvent) {
    let Some(action) = TrayAction::of(&event.id().0) else {
        return;
    };
    match action {
        TrayAction::Search => toggle_search(app, false),
        TrayAction::Settings => ask_last_used(app, MenuAction::Settings),
        TrayAction::Focus(label) => window_view::focus(app, &label),
        TrayAction::Quit => app.exit(0),
        TrayAction::NewWindow => {
            let app = app.clone();
            tauri::async_runtime::spawn_blocking(move || {
                let _ = window_view::open(&app, Opening::Everything);
            });
        }
        TrayAction::ReopenLast => {
            let app = app.clone();
            tauri::async_runtime::spawn_blocking(move || {
                let _ = window_view::reach(&app, Reach::LastUsed);
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn open(label: &str, title: &str) -> OpenWindow {
        OpenWindow {
            label: label.into(),
            title: title.into(),
        }
    }

    #[test]
    fn the_menu_lists_each_open_window_by_title_or_reopen_last_window_when_none() {
        let windows = [open("main", "app — main"), open("w2", "notes")];
        assert_eq!(
            window_items(&windows),
            [
                (TrayAction::Focus("main".into()), "app — main".to_owned()),
                (TrayAction::Focus("w2".into()), "notes".to_owned()),
            ]
        );
        assert_eq!(
            window_items(&[]),
            [(TrayAction::ReopenLast, "Reopen last window".to_owned())]
        );
    }

    #[test]
    fn a_menu_bar_item_maps_back_from_its_id_and_the_app_menu_never_reads_it_as_an_action() {
        let actions = [
            TrayAction::Search,
            TrayAction::NewWindow,
            TrayAction::Focus("w2".into()),
            TrayAction::ReopenLast,
            TrayAction::Settings,
            TrayAction::Quit,
        ];
        for action in actions {
            let id = action.id();
            assert_eq!(TrayAction::of(&id), Some(action), "{id}");
            assert!(serde_json::from_str::<MenuAction>(&id).is_err(), "{id}");
        }
        let app_menu_id = serde_json::to_string(&MenuAction::Settings).unwrap();
        assert_eq!(TrayAction::of(&app_menu_id), None);
    }
}
