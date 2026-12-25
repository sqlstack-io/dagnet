//! The files one Python node module's imports and package initializers run, for its identity.

use std::path::PathBuf;

use dagnet_discovery::module_imports::main::imported_files::imported_files;
use pyo3::prelude::{Python, pyfunction};

/// The enclosing package inits, then the files `source`'s imports run from `search_roots`, once each.
#[pyfunction]
#[pyo3(signature = (*, path, source, search_roots))]
pub(crate) fn python_imported_files(
    py: Python<'_>,
    path: PathBuf,
    source: &str,
    search_roots: Vec<PathBuf>,
) -> Vec<PathBuf> {
    let version = py.version_info();
    py.detach(|| imported_files(&path, source, &search_roots, (version.major, version.minor)))
}
