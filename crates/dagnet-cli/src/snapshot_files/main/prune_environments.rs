//! Remove the task process environments, one per `uv.lock` hash, that no run has used for a while.

use std::path::Path;
use std::time::{Duration, SystemTime};

use crate::snapshot_files::_helpers::pruning::remove;
use crate::snapshot_files::constants::{ENVIRONMENT_USED_MARKER, UNFINISHED_PREFIX};

/// Remove each environment under `root` that no task process has started from for `unused`, and what an earlier prune left half removed. An environment a task process is preparing holds its lock and stays.
pub fn prune_environments(root: &Path, unused: Duration) -> std::io::Result<()> {
    if !root.exists() {
        return Ok(());
    }
    let now = SystemTime::now();
    for entry in std::fs::read_dir(root)?.flatten() {
        let path = entry.path();
        let name = entry.file_name().to_string_lossy().into_owned();
        if name.starts_with(UNFINISHED_PREFIX) {
            remove(&path)?;
            continue;
        }
        if !path.is_dir() || !unused_for(&path, now, unused)? {
            continue;
        }
        remove_unused(root, &path, (now, unused))?;
    }
    Ok(())
}

/// Remove the environment at `path` under its lock, unless a task process holds the lock or started from it meanwhile; renamed unfinished first, so a task process waiting for the lock builds it again instead of starting from a half removed one.
fn remove_unused(
    root: &Path,
    path: &Path,
    (now, unused): (SystemTime, Duration),
) -> std::io::Result<()> {
    let lock = std::fs::OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .open(path.with_extension("lock"))?;
    if lock.try_lock().is_err() || !unused_for(path, now, unused)? {
        return Ok(());
    }
    let unfinished = root.join(format!("{UNFINISHED_PREFIX}{}", uuid::Uuid::new_v4()));
    std::fs::rename(path, &unfinished)?;
    drop(lock);
    remove(&unfinished)
}

/// Whether the environment at `path` was last started from, or else last changed, at least `unused` before `now`.
fn unused_for(path: &Path, now: SystemTime, unused: Duration) -> std::io::Result<bool> {
    let marker = path.join(ENVIRONMENT_USED_MARKER);
    let used = match std::fs::metadata(&marker) {
        Ok(metadata) => metadata.modified()?,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            std::fs::metadata(path)?.modified()?
        }
        Err(error) => return Err(error),
    };
    Ok(now.duration_since(used).is_ok_and(|age| age >= unused))
}
