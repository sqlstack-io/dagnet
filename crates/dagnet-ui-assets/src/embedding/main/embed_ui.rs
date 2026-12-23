//! With the calling crate's `ui` feature, embed the built web UI; without it, embed nothing.

use std::io::{Error, Result};
use std::path::{Path, PathBuf};

use crate::embedding::_helpers::table::asset_table;
use crate::embedding::models::UiBuild;

/// Write `OUT_DIR/ui_assets.rs`, a slice expression of `UiAsset` values, and return what to tell Cargo.
pub fn embed_ui(build: &UiBuild<'_>) -> Result<Vec<String>> {
    let mut directives = vec![
        format!("cargo:rerun-if-env-changed={}", build.dist_variable),
        format!("cargo:rerun-if-env-changed={}", build.required_variable),
    ];
    let mut table = String::from("&[]\n");
    if std::env::var_os("CARGO_FEATURE_UI").is_some() {
        let dist = std::env::var_os(build.dist_variable).map_or_else(
            || Path::new(&variable("CARGO_MANIFEST_DIR")).join(build.dist),
            PathBuf::from,
        );
        directives.push(format!("cargo:rerun-if-changed={}", dist.display()));
        if dist.join("index.html").is_file() {
            table = asset_table(&dist)?;
        } else {
            let message = format!(
                "{} will not serve the UI: {} has no index.html; {} or set {}",
                build.server,
                dist.display(),
                build.build_hint,
                build.dist_variable
            );
            if std::env::var_os(build.required_variable).is_some() {
                return Err(Error::other(message));
            }
            directives.push(format!("cargo:warning={message}"));
        }
    }
    std::fs::write(Path::new(&variable("OUT_DIR")).join("ui_assets.rs"), table)?;
    Ok(directives)
}

/// A variable Cargo sets for every build script; empty outside one, which then fails on the path.
fn variable(name: &str) -> std::ffi::OsString {
    std::env::var_os(name).unwrap_or_default()
}
