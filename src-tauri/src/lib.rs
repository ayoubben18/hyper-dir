mod blocking;
mod bridge;
mod content;
mod error;
mod external;
mod file_diff;
mod git;
mod git_status;
mod menu;
mod registry;
mod revision;
mod search;
mod settings;
mod store;
mod themes;
mod watch;
mod window_view;
mod worktree_files;
mod worktree_watch;

use tauri_plugin_window_state::StateFlags;

pub fn run() {
    let builder = bridge::builder();

    #[cfg(debug_assertions)]
    bridge::export(&builder, bridge::BINDINGS_PATH).expect("export TypeScript bindings");

    tauri::Builder::default()
        .plugin(
            // Only the frame: restored decorations or visibility would fight `window_view`.
            tauri_plugin_window_state::Builder::new()
                .with_state_flags(
                    StateFlags::POSITION
                        | StateFlags::SIZE
                        | StateFlags::MAXIMIZED
                        | StateFlags::FULLSCREEN,
                )
                .build(),
        )
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .menu(menu::build)
        .on_menu_event(menu::on_event)
        .invoke_handler(builder.invoke_handler())
        .setup(move |app| {
            builder.mount_events(app)?;
            watch::setup(app.handle());
            settings::setup(app.handle())?;
            themes::setup(app.handle())?;
            registry::setup(app.handle())?;
            worktree_watch::setup(app.handle());
            git_status::setup(app.handle());
            window_view::setup(app.handle())?;
            search::setup(app.handle());
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("run hyper-dir");
}
