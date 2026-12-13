//! The native menu bar.

use serde::{Deserialize, Serialize};
use specta::Type;
use tauri::{
    AppHandle, Manager,
    menu::{Menu, MenuBuilder, MenuEvent, MenuItemBuilder, SubmenuBuilder, WINDOW_SUBMENU_ID},
};
use tauri_specta::Event;

const SETTINGS: &str = "settings";
const NEW_WINDOW: &str = "new-window";
const CLOSE_WINDOW: &str = "close-window";

/// The user chose Settings… in the menu; the UI opens its Settings panel.
#[derive(Debug, Clone, Serialize, Deserialize, Type, Event)]
pub struct SettingsRequested;

/// The user chose New Window (⌘N); sent to the focused Window only, which opens its New
/// window popover.
#[derive(Debug, Clone, Serialize, Deserialize, Type, Event)]
pub struct NewWindowRequested;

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
    let new_window = MenuItemBuilder::with_id(NEW_WINDOW, "New Window")
        .accelerator("CmdOrCtrl+N")
        .build(app)?;
    // ⌘W closes a Tab in the reader, so closing the Window moves to ⌘⇧W.
    let close_window = MenuItemBuilder::with_id(CLOSE_WINDOW, "Close Window")
        .accelerator("CmdOrCtrl+Shift+W")
        .build(app)?;
    let file = SubmenuBuilder::new(app, "File")
        .item(&new_window)
        .separator()
        .item(&close_window)
        .build()?;
    // This id makes it the app's windows menu: macOS lists the open Windows in it.
    let window = SubmenuBuilder::with_id(app, WINDOW_SUBMENU_ID, "Window")
        .minimize()
        .maximize()
        .fullscreen()
        .build()?;
    MenuBuilder::new(app)
        .items(&[&app_menu, &file, &edit, &window])
        .build()
}

pub fn on_event(app: &AppHandle, event: MenuEvent) {
    if event.id() == SETTINGS {
        let _ = SettingsRequested.emit(app);
        return;
    }
    let focused =
        (app.webview_windows().into_values()).find(|window| window.is_focused().unwrap_or(false));
    let Some(window) = focused else {
        return;
    };
    if event.id() == NEW_WINDOW {
        let _ = NewWindowRequested.emit_to(app, window.label());
    } else if event.id() == CLOSE_WINDOW {
        let _ = window.close();
    }
}
