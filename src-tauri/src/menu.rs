//! The native menu bar.

use serde::{Deserialize, Serialize};
use specta::Type;
use tauri::{
    AppHandle, Manager,
    menu::{Menu, MenuBuilder, MenuEvent, MenuItemBuilder, SubmenuBuilder},
};
use tauri_specta::Event;

const SETTINGS: &str = "settings";
const CLOSE_WINDOW: &str = "close-window";

/// The user chose Settings… in the menu; the UI opens its Settings panel.
#[derive(Debug, Clone, Serialize, Deserialize, Type, Event)]
pub struct SettingsRequested;

pub fn build(app: &AppHandle) -> tauri::Result<Menu<tauri::Wry>> {
    let settings = MenuItemBuilder::with_id(SETTINGS, "Settings…")
        .accelerator("CmdOrCtrl+,")
        .build(app)?;
    let app_menu = SubmenuBuilder::new(app, "hyper-dir")
        .about(None)
        .separator()
        .item(&settings)
        .separator()
        .services()
        .separator()
        .hide()
        .hide_others()
        .show_all()
        .separator()
        .quit()
        .build()?;
    let edit = SubmenuBuilder::new(app, "Edit")
        .undo()
        .redo()
        .separator()
        .cut()
        .copy()
        .paste()
        .select_all()
        .build()?;
    // ⌘W closes a Tab in the reader, so closing the Window moves to ⌘⇧W.
    let close_window = MenuItemBuilder::with_id(CLOSE_WINDOW, "Close Window")
        .accelerator("CmdOrCtrl+Shift+W")
        .build(app)?;
    let window = SubmenuBuilder::new(app, "Window")
        .minimize()
        .maximize()
        .fullscreen()
        .separator()
        .item(&close_window)
        .build()?;
    MenuBuilder::new(app)
        .items(&[&app_menu, &edit, &window])
        .build()
}

pub fn on_event(app: &AppHandle, event: MenuEvent) {
    if event.id() == SETTINGS {
        let _ = SettingsRequested.emit(app);
    } else if event.id() == CLOSE_WINDOW {
        let focused = (app.webview_windows().into_values())
            .find(|window| window.is_focused().unwrap_or(false));
        if let Some(window) = focused {
            let _ = window.close();
        }
    }
}
