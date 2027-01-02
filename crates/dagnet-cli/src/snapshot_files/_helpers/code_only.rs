//! A run can leave files beside the installed source. A content manifest cannot identify their paths.

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

use crate::snapshot_files::_helpers::blobs::blob_name;

/// Require one regular file per listed content. Even a second copy of listed bytes could be output.
pub(crate) fn code_only(copy: &Path, manifest: &Path) -> std::io::Result<bool> {
    if !fs::symlink_metadata(copy)?.is_dir() || !fs::symlink_metadata(manifest)?.is_file() {
        return Ok(false);
    }
    let text: String = fs::read_to_string(manifest)?;
    let mut remaining: BTreeSet<&str> = text.lines().collect();
    let mut folders: Vec<PathBuf> = vec![copy.to_owned()];
    while let Some(folder) = folders.pop() {
        for entry in fs::read_dir(folder)? {
            let entry = entry?;
            let kind = entry.file_type()?;
            if kind.is_dir() {
                folders.push(entry.path());
            } else if kind.is_file() {
                let digest = blake3::Hasher::new()
                    .update_reader(fs::File::open(entry.path())?)?
                    .finalize();
                let name = blob_name(digest.to_hex().as_str(), &entry.metadata()?.permissions());
                if !remaining.remove(name.as_str()) {
                    return Ok(false);
                }
            } else {
                return Ok(false);
            }
        }
    }
    Ok(remaining.is_empty())
}

/// Check every target in the published project, since the live project may already have changed.
pub(crate) fn external_stores(copy: &Path) -> std::io::Result<bool> {
    let source = fs::read_to_string(copy.join("dagnet_project.toml"))?;
    let project: toml::Table = toml::from_str(&source).map_err(std::io::Error::other)?;
    let Some(targets) = project.get("targets").and_then(toml::Value::as_table) else {
        return Ok(false);
    };
    Ok(!targets.is_empty()
        && targets.values().all(|target| {
            target
                .get("artifact_store")
                .and_then(toml::Value::as_str)
                .is_some_and(|store| {
                    store.starts_with("s3://")
                        || store
                            .strip_prefix("file://")
                            .is_some_and(|path| Path::new(path).is_absolute())
                })
        }))
}
