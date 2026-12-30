use crate::orchestration_files::main::position::position;

use crate::orchestration_files::errors::FileError;
/// An error at byte `offset`.
pub fn error_at(text: &str, offset: usize, message: String) -> FileError {
    FileError {
        message,
        position: position(text, offset),
        help: None,
    }
}
