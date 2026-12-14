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
    /// `git` is not installed (on macOS: the Xcode Command Line Tools are missing).
    GitMissing,
    /// The folder is not inside a git repository.
    NotARepository,
    /// The folder is in a bare repository, which has no Main worktree.
    BareRepository,
    /// The folder does not exist.
    FolderMissing,
    /// git ran and failed (or timed out); the message carries its stderr.
    GitFailed,
    /// The folder's repository is already a Project; the message names it.
    AlreadyRegistered,
    /// The path leaves its Worktree: `..`, an absolute path, a symlink pointing outside, or
    /// anything under `.git`.
    OutsideWorktree,
    /// The Worktree is not one of a registered Project's, or a named Project or Group is
    /// not in the Registry (or not where the call says it is).
    NotRegistered,
    /// A Group's name is blank.
    EmptyName,
    /// A link to open outside the app is not http, https or mailto.
    UnsupportedLink,
    /// Something at an install place is not this app's (an `hd` pointing elsewhere, another
    /// workflow); it is left alone.
    NotOurs,
    /// The user cancelled the macOS admin prompt.
    PromptCancelled,
}

pub type CoreResult<T> = Result<T, CoreError>;

impl CoreError {
    pub fn new(kind: CoreErrorKind, message: impl Into<String>) -> Self {
        Self {
            kind,
            message: message.into(),
        }
    }

    /// `folderMissing` when `folder` is not found; any other failure as `io`.
    pub fn at_folder(error: std::io::Error, folder: &std::path::Path) -> Self {
        match error.kind() {
            std::io::ErrorKind::NotFound => Self::new(
                CoreErrorKind::FolderMissing,
                format!("{} does not exist", folder.display()),
            ),
            _ => error.into(),
        }
    }
}

impl From<std::io::Error> for CoreError {
    fn from(error: std::io::Error) -> Self {
        Self {
            kind: CoreErrorKind::Io,
            message: error.to_string(),
        }
    }
}
