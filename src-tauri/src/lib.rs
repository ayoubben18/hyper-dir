mod bridge;
mod error;
#[allow(dead_code, unused_imports)] // Until the Registry, its first caller, lands.
mod git;
mod menu;
mod settings;
mod store;
mod themes;

use tauri_plugin_window_state::StateFlags;

pub fn run() {
    let builder = bridge::builder();

    #[cfg(debug_assertions)]
    bridge::export(&builder, bridge::BINDINGS_PATH).expect("export TypeScript bindings");

    tauri::Builder::default()
        .plugin(
            // Only the frame: restored decorations or visibility would fight the config.
            tauri_plugin_window_state::Builder::new()
                .with_state_flags(
                    StateFlags::POSITION
                        | StateFlags::SIZE
                        | StateFlags::MAXIMIZED
                        | StateFlags::FULLSCREEN,
                )
                .build(),
        )
        .menu(menu::build)
        .on_menu_event(menu::on_event)
        .invoke_handler(builder.invoke_handler())
        .setup(move |app| {
            builder.mount_events(app)?;
            settings::setup(app.handle())?;
            themes::setup(app.handle());
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("run hyper-dir");
}
