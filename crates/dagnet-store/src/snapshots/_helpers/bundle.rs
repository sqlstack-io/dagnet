//! Keep advisory locks on separate files: closing a second handle to the database itself can disturb SQLite's locks.
use crate::store::errors::ControlError;
use std::fs::{File, OpenOptions, TryLockError};
use std::path::Path;

pub(crate) fn file_guard(
    db: &Path,
    stripe: u32,
    exclusive: bool,
) -> Result<Option<File>, ControlError> {
    let mut path = db.as_os_str().to_owned();
    path.push(format!(".bundles-{:x}.lock", stripe % 16));
    let file = OpenOptions::new()
        .create(true)
        .truncate(false)
        .read(true)
        .write(true)
        .open(path)?;
    match if exclusive {
        file.try_lock()
    } else {
        file.try_lock_shared()
    } {
        Ok(()) => Ok(Some(file)),
        Err(TryLockError::WouldBlock) => Ok(None),
        Err(TryLockError::Error(e)) => Err(e.into()),
    }
}
