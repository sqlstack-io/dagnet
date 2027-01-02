//! Remove a location's copies outside the kept snapshots, then every content no copy lists.

use std::collections::BTreeSet;
use std::io::Write;
use std::path::{Path, PathBuf};

use uuid::Uuid;

use crate::snapshot_files::_helpers::code_only::{code_only, external_stores};
use crate::snapshot_files::_helpers::layout::{blobs_dir, location_dir};
use crate::snapshot_files::_helpers::pruning::{
    listed_contents, remove, stale_content, stale_entry,
};
use crate::snapshot_files::constants::{MANIFEST_EXTENSION, UNFINISHED_PREFIX};

/// Keep only the copies of `kept` for `location_id`; contents another location's copy lists stay.
pub fn prune_snapshot_files(
    root: &Path,
    location_id: Uuid,
    kept: &BTreeSet<Uuid>,
) -> std::io::Result<()> {
    let location: PathBuf = location_dir(root, location_id);
    if !location.exists() {
        return Ok(());
    }
    for entry in std::fs::read_dir(&location)? {
        let path = entry?.path();
        if stale_entry(&path, kept)? {
            prune_entry(&location, &path, root.ends_with(".dagnet/snapshots"))?;
        }
    }
    let listed: BTreeSet<String> = listed_contents(root)?;
    for entry in std::fs::read_dir(blobs_dir(root))?.flatten() {
        if stale_content(&entry.path(), &listed)? {
            remove(&entry.path())?;
        }
    }
    Ok(())
}

/// Remove a manifest only after its copy, regardless of directory iteration order.
fn prune_entry(location: &Path, path: &Path, dagnet: bool) -> std::io::Result<()> {
    if path
        .extension()
        .is_some_and(|ext| ext == MANIFEST_EXTENSION)
    {
        if path.try_exists()?
            && !path.with_extension("").try_exists()?
            && path.symlink_metadata()?.is_file()
        {
            remove(path)?;
        }
        return Ok(());
    }
    let manifest = path.with_extension(MANIFEST_EXTENSION);
    if !code_only(path, &manifest).unwrap_or(false)
        || (dagnet && !external_stores(path).unwrap_or(false))
    {
        drop(writeln!(
            std::io::stderr().lock(),
            "Skipping snapshot cleanup for {}: cannot verify that it contains only installed code; it may hold outputs",
            path.display()
        ));
        return Ok(());
    }
    remove(&unfinished_first(location, path.to_owned())?)?;
    remove(&manifest)
}

/// A finished copy renamed unfinished before its removal, so one only partly removed is never started from; a later prune removes the rest.
fn unfinished_first(location: &Path, entry: PathBuf) -> std::io::Result<PathBuf> {
    let finished: bool = entry.is_dir()
        && !entry
            .file_name()
            .is_some_and(|name| name.to_string_lossy().starts_with(UNFINISHED_PREFIX));
    if !finished {
        return Ok(entry);
    }
    let unfinished: PathBuf = location.join(format!("{UNFINISHED_PREFIX}{}", Uuid::new_v4()));
    match std::fs::rename(&entry, &unfinished) {
        Ok(()) => Ok(unfinished),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(entry),
        Err(error) => Err(error),
    }
}
