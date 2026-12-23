//! The built UI's files as Rust source.

use std::io::Result;
use std::path::{Path, PathBuf};

/// A slice expression with one `UiAsset` per file under `dist`, ordered by the path it is served at.
pub(crate) fn asset_table(dist: &Path) -> Result<String> {
    let mut files: Vec<(String, PathBuf)> = files_under(dist, dist)?;
    files.sort();
    let entries: String = files
        .iter()
        .map(|(route, file)| {
            format!(
                "    UiAsset {{ path: {route:?}, body: include_bytes!({:?}) }},\n",
                file.display()
            )
        })
        .collect();
    Ok(format!("&[\n{entries}]\n"))
}

/// Every file under `directory`, as the path it is served at and where it is on disk.
fn files_under(root: &Path, directory: &Path) -> Result<Vec<(String, PathBuf)>> {
    let mut files: Vec<(String, PathBuf)> = Vec::new();
    for entry in std::fs::read_dir(directory)? {
        let path = entry?.path();
        if path.is_dir() {
            files.extend(files_under(root, &path)?);
        } else {
            let route = path
                .strip_prefix(root)
                .map_err(std::io::Error::other)?
                .components()
                .map(|part| part.as_os_str().to_string_lossy().into_owned())
                .collect::<Vec<_>>()
                .join("/");
            files.push((format!("/{route}"), path.canonicalize()?));
        }
    }
    Ok(files)
}
