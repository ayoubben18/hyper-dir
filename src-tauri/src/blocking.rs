//! Work that blocks (git, the file system, native dialogs) runs on a blocking thread, never
//! the main one, so commands that do it stay `async`.

use crate::error::{CoreError, CoreErrorKind, CoreResult};

pub async fn off_main<T: Send + 'static>(
    work: impl FnOnce() -> CoreResult<T> + Send + 'static,
) -> CoreResult<T> {
    tauri::async_runtime::spawn_blocking(work)
        .await
        .map_err(|error| CoreError::new(CoreErrorKind::Io, error.to_string()))?
}
