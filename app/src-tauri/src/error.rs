//! The one error type every command returns, shaped for the frontend.

use guidetone_chart_model::Issue;
use guidetone_library::{FileError, LibraryError};
use serde::Serialize;
use specta::Type;

/// Why a command failed. `kind` tells the UI what to do; `message` is for people.
#[derive(Debug, Clone, PartialEq, Serialize, Type, thiserror::Error)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum CommandError {
    /// No library folder has been chosen yet.
    #[error("no library folder is open")]
    NoLibrary,
    /// The song has validation errors and was not saved. `issues` holds every
    /// problem found, warnings included.
    #[error("{message}")]
    Invalid { message: String, issues: Vec<Issue> },
    /// The path isn't a file of the right type inside the library folder.
    #[error("{message}")]
    OutsideLibrary { message: String },
    /// Anything else (I/O, a broken file, the index).
    #[error("{message}")]
    Failed { message: String },
}

impl CommandError {
    pub fn failed(message: impl ToString) -> Self {
        Self::Failed {
            message: message.to_string(),
        }
    }
}

impl From<LibraryError> for CommandError {
    fn from(e: LibraryError) -> Self {
        let message = e.to_string();
        match e {
            LibraryError::File(FileError::Invalid { issues, .. }) => {
                Self::Invalid { message, issues }
            }
            LibraryError::OutsideLibrary { .. } => Self::OutsideLibrary { message },
            _ => Self::Failed { message },
        }
    }
}
