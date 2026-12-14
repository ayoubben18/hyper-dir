//! Work that blocks (git, the file system, native dialogs) runs on a blocking thread, never
//! the main one, so commands that do it stay `async`.

use crate::error::{CoreError, CoreErrorKind, CoreResult};

/// Runs `work` on a blocking thread that nobody waits for: a hotkey, a menu bar click or a
/// relaunch has no caller to hear it failed.
pub fn detach(work: impl FnOnce() + Send + 'static) {
    tauri::async_runtime::spawn_blocking(work);
}

pub async fn off_main<T: Send + 'static>(
    work: impl FnOnce() -> CoreResult<T> + Send + 'static,
) -> CoreResult<T> {
    tauri::async_runtime::spawn_blocking(work)
        .await
        .map_err(|error| CoreError::new(CoreErrorKind::Io, error.to_string()))?
}
