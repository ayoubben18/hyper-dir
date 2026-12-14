mod always_on;
mod blocking;
mod bridge;
mod content;
mod error;
mod external;
mod file_diff;
mod git;
mod git_status;
mod integrations;
mod menu;
mod open_paths;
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
    let launch = if std::env::args().any(|arg| arg == always_on::LOGIN_ARG) {
        window_view::Launch::AtLogin
    } else {
        window_view::Launch::Restore
    };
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
        .plugin(always_on::hotkey_plugin())
        .plugin(always_on::launch_at_login_plugin())
        .menu(menu::build)
        .on_menu_event(menu::on_event)
        .manage(open_paths::OpenPathsState::default())
        .invoke_handler(builder.invoke_handler())
        .setup(move |app| {
            builder.mount_events(app)?;
            watch::setup(app.handle());
            settings::setup(app.handle())?;
            themes::setup(app.handle())?;
            registry::setup(app.handle())?;
            worktree_watch::setup(app.handle());
            git_status::setup(app.handle());
            window_view::setup(app.handle(), launch)?;
            always_on::setup(app.handle())?;
            search::setup(app.handle());
            open_paths::setup(app.handle());
            Ok(())
        })
        .build(tauri::generate_context!())
        .expect("build hyper-dir")
        .run(|app, event| {
            window_view::on_run_event(app, &event);
            // At a cold launch Opened may come before setup; `open_paths` holds it until then.
            #[cfg(target_os = "macos")]
            if let tauri::RunEvent::Opened { urls } = event {
                open_paths::opened(app, urls);
            }
        });
}
