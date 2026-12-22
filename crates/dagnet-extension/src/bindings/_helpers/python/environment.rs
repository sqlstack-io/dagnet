//! Read the active target's environment before importing user modules.
use dagnet_project::env_file::main::{choice::choice, chosen_pairs::chosen_pairs};
use dagnet_project::env_file::models::ChoiceSource;
use dagnet_project::env_file::types::ChosenPairs;
use pyo3::exceptions::PyValueError;
use pyo3::prelude::{PyResult, pyfunction};
use std::path::PathBuf;

#[pyfunction]
pub(crate) fn project_environment(
    project_dir: PathBuf,
    text: Option<String>,
    target: Option<String>,
) -> PyResult<ChosenPairs> {
    let file = choice(
        ChoiceSource {
            project_dir,
            text,
            target,
        },
        "dagnet_project.toml",
    );
    chosen_pairs(&file).map_err(|error| PyValueError::new_err(error.message()))
}
