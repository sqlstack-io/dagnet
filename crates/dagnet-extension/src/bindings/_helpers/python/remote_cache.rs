//! A remote host owns only its own code copies, never the shared server cache.
use crate::bindings::_helpers::python::store::log;
use dagnet_cli::snapshot_files::main::prune_snapshot_files::prune_snapshot_files;
use std::collections::BTreeSet;
use std::fs::{self, File};
use std::io;
use std::path::{Path, PathBuf};
use std::time::Duration;
use uuid::Uuid;

pub(super) fn start(root: &Path) -> io::Result<()> {
    let shared = std::env::current_dir()?.join(".dagnet/snapshots");
    if shared.symlink_metadata().is_ok_and(|m| m.is_dir()) {
        let size = logical_size(&shared).map_or_else(
            |_| "size unavailable".into(),
            |n| format!("{n} logical bytes"),
        );
        log(&format!(
            "Shared snapshot copies at {} ({size}): delete only after confirming no server or older worker uses this folder.",
            shared.display()
        ));
    }
    for path in [
        Path::new(".dagnet"),
        Path::new(".dagnet/worker-snapshots"),
        root,
    ] {
        if !path.try_exists()? {
            fs::create_dir_all(path)?;
        }
        if !path.symlink_metadata()?.is_dir() {
            return Err(io::Error::other(
                "Expected a private worker cache directory",
            ));
        }
    }
    Ok(())
}

fn logical_size(path: &Path) -> io::Result<u64> {
    let mut bytes = 0;
    for entry in fs::read_dir(path)? {
        let entry = entry?;
        let metadata = entry.metadata()?;
        if metadata.is_dir() {
            bytes += logical_size(&entry.path())?;
        } else if metadata.is_file() {
            bytes += metadata.len();
        }
    }
    Ok(bytes)
}

pub(super) fn gate(root: &Path) -> io::Result<File> {
    File::options()
        .write(true)
        .create(true)
        .truncate(false)
        .open(root.join(".lock"))
}

/// Take the lock while idle so only the child's install waits, never the supervisor's heartbeat.
pub(super) fn sweep(root: PathBuf) {
    let lock = match gate(&root) {
        Ok(lock) => lock,
        Err(error) => return log(&format!("Cannot lock worker snapshot cache: {error}")),
    };
    if lock.try_lock().is_err() {
        return;
    }
    drop(tokio::task::spawn_blocking(move || {
        if let Err(error) = prune(&root) {
            log(&format!("Cannot prune worker snapshot copies: {error}"));
        }
        drop(lock);
    }));
}

fn prune(root: &Path) -> io::Result<()> {
    let mut locations: Vec<(Uuid, BTreeSet<Uuid>)> = Vec::new();
    for entry in fs::read_dir(root)? {
        let entry = entry?;
        if entry.file_type()?.is_symlink() {
            return Err(io::Error::other("Unexpected link in worker snapshot cache"));
        }
        let Ok(id) = entry.file_name().to_string_lossy().parse::<Uuid>() else {
            continue;
        };
        let mut kept: BTreeSet<Uuid> = BTreeSet::new();
        for file in fs::read_dir(entry.path())? {
            let file = file?;
            if file.file_type()?.is_symlink() {
                return Err(io::Error::other(
                    "Unexpected link in worker snapshot location",
                ));
            }
            if let Ok(snapshot) = file.file_name().to_string_lossy().parse::<Uuid>() {
                let used = file.path().with_extension("blobs").metadata()?.modified()?;
                if !used
                    .elapsed()
                    .is_ok_and(|age| age >= Duration::from_secs(7 * 86400))
                {
                    kept.insert(snapshot);
                }
            }
        }
        locations.push((id, kept));
    }
    for (id, kept) in locations {
        prune_snapshot_files(root, id, &kept)?;
    }
    Ok(())
}
