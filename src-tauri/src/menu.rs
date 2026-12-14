//! The native menu bar.

use serde::{Deserialize, Serialize};
use specta::Type;
use tauri::Manager;
use tauri::{
    AppHandle, Wry,
    menu::{
        Menu, MenuBuilder, MenuEvent, MenuItem, MenuItemBuilder, SubmenuBuilder, WINDOW_SUBMENU_ID,
    },
};
use tauri_specta::Event;

use crate::settings::{self, SettingsChanges, SettingsState};

const CLOSE_WINDOW: &str = "close-window";
const ZOOM_IN: &str = "zoom-in";
const ZOOM_OUT: &str = "zoom-out";
const ZOOM_ACTUAL: &str = "zoom-actual";

/// A menu item the focused Window handles itself, or an action the menu bar icon and the
/// Search hotkey ask of a Window (`Reach::Ask`).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum MenuAction {
    /// Settings… (⌘,): open the Settings panel.
    Settings,
    /// New Window (⌘N): open the New window popover.
    NewWindow,
    /// Search All Projects (⌘⇧F): the Spotlight, scope all.
    SearchAll,
    /// Search This Project (⌘⌥F): toggle the scope to the current Project.
    SearchProject,
    /// Go to File (⌘P): the Spotlight, names only.
    GoToFile,
    /// The Search hotkey or the menu bar's Search All Projects: the Spotlight, its field
    /// focused and the query selected; when `was_active` (hyper-dir was the active app) and
    /// the field already has focus, hide the app instead.
    #[serde(rename_all = "camelCase")]
    ToggleSearch { was_active: bool },
}

/// The user chose a menu item; sent to the focused Window only, and dropped when no Window
/// is focused.
#[derive(Debug, Clone, Serialize, Deserialize, Type, Event)]
pub struct MenuRequested {
    pub action: MenuAction,
}

// An action's menu id is its JSON, so a chosen item maps back to its action without a table.
fn item(
    app: &AppHandle,
    action: MenuAction,
    text: &str,
    accelerator: &str,
) -> tauri::Result<MenuItem<Wry>> {
    let id = serde_json::to_string(&action).expect("a unit variant serializes");
    MenuItemBuilder::with_id(id, text)
        .accelerator(accelerator)
        .build(app)
}

pub fn build(app: &AppHandle) -> tauri::Result<Menu<Wry>> {
    let settings = item(app, MenuAction::Settings, "Settings…", "CmdOrCtrl+,")?;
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
    let search_all = item(
        app,
        MenuAction::SearchAll,
        "Search All Projects",
        "CmdOrCtrl+Shift+F",
    )?;
    let search_project = item(
        app,
        MenuAction::SearchProject,
        "Search This Project",
        "CmdOrCtrl+Alt+F",
    )?;
    let go_to_file = item(app, MenuAction::GoToFile, "Go to File", "CmdOrCtrl+P")?;
    let find = SubmenuBuilder::new(app, "Find")
        .item(&search_all)
        .item(&search_project)
        .item(&go_to_file)
        .build()?;
    let edit = SubmenuBuilder::new(app, "Edit")
        .undo()
        .redo()
        .separator()
        .cut()
        .copy()
        .paste()
        .select_all()
        .separator()
        .item(&find)
        .build()?;
    let new_window = item(app, MenuAction::NewWindow, "New Window", "CmdOrCtrl+N")?;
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
    // The core applies zoom to every Window itself, so these never reach a Window.
    let zoom = |id: &str, text: &str, accelerator: &str| {
        MenuItemBuilder::with_id(id, text)
            .accelerator(accelerator)
            .build(app)
    };
    let view = SubmenuBuilder::new(app, "View")
        .item(&zoom(ZOOM_ACTUAL, "Actual Size", "CmdOrCtrl+0")?)
        .item(&zoom(ZOOM_IN, "Zoom In", "CmdOrCtrl+=")?)
        .item(&zoom(ZOOM_OUT, "Zoom Out", "CmdOrCtrl+-")?)
        .build()?;
    MenuBuilder::new(app)
        .items(&[&app_menu, &file, &edit, &view, &window])
        .build()
}

pub fn on_event(app: &AppHandle, event: MenuEvent) {
    if let Some(zoom) = zoomed(app, event.id().as_ref()) {
        let changes = SettingsChanges {
            zoom: Some(zoom),
            ..SettingsChanges::default()
        };
        let _ = settings::update(app, changes);
        return;
    }
    let Some(window) = crate::window_view::focused(app) else {
        return;
    };
    if event.id() == CLOSE_WINDOW {
        let _ = window.close();
    } else if let Ok(action) = serde_json::from_str(&event.id().0) {
        let _ = MenuRequested { action }.emit_to(app, window.label());
    }
}

/// The zoom a zoom item asks for, or `None` for any other item.
fn zoomed(app: &AppHandle, id: &str) -> Option<u16> {
    let zoom = app.state::<SettingsState>().current().zoom;
    match id {
        ZOOM_IN => Some(zoom.saturating_add(settings::ZOOM_STEP)),
        ZOOM_OUT => Some(zoom.saturating_sub(settings::ZOOM_STEP)),
        ZOOM_ACTUAL => Some(settings::ZOOM_ACTUAL),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_chosen_menu_item_maps_back_to_its_action_from_its_id() {
        let actions = [
            MenuAction::Settings,
            MenuAction::NewWindow,
            MenuAction::SearchAll,
            MenuAction::SearchProject,
            MenuAction::GoToFile,
        ];
        for action in actions {
            let id = serde_json::to_string(&action).unwrap();
            assert_eq!(serde_json::from_str::<MenuAction>(&id).unwrap(), action);
        }
    }
}
