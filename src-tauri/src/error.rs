use serde::{Deserialize, Serialize};
use specta::Type;

/// The one error shape every command returns; the UI receives it unchanged.
#[derive(Debug, Clone, Serialize, Deserialize, Type)]
pub struct CoreError {
    pub kind: CoreErrorKind,
    pub message: String,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum CoreErrorKind {
    /// Reading or writing a file on disk failed.
    Io,
    /// The call never reached a command (unknown command, bad arguments, broken IPC).
    /// Produced by the UI side of the bridge, never by a command.
    Ipc,
}

pub type CoreResult<T> = Result<T, CoreError>;

impl From<std::io::Error> for CoreError {
    fn from(error: std::io::Error) -> Self {
        Self {
            kind: CoreErrorKind::Io,
            message: error.to_string(),
        }
    }
}
