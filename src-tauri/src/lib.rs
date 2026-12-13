mod bridge;
mod error;
mod settings;

pub fn run() {
    let builder = bridge::builder();

    #[cfg(debug_assertions)]
    bridge::export(&builder, bridge::BINDINGS_PATH).expect("export TypeScript bindings");

    tauri::Builder::default()
        .invoke_handler(builder.invoke_handler())
        .setup(move |app| {
            builder.mount_events(app)?;
            settings::setup(app.handle())?;
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("run hyper-dir");
}
