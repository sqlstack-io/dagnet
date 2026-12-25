//! Resolve parsed selector parts against a discovered asset graph.

use pyo3::exceptions::PyValueError;
use pyo3::prelude::{PyResult, pyfunction};
use std::collections::{HashMap, HashSet};

/// The selected assets and checks in build order; `dgn build` resolves `job:<name>` from the project's job files before it selects, so no jobs are passed.
#[pyfunction]
pub(crate) fn asset_order(
    parents: Vec<(String, Vec<String>)>,
    tags: HashMap<String, Vec<String>>,
    checks: HashSet<String>,
    selectors: (&str, &str, bool),
) -> PyResult<Vec<String>> {
    dagnet_planner::plan::main::asset_order::asset_order(
        parents,
        tags,
        (checks, &dagnet_planner::plan::models::JobNodes::default()),
        selectors,
    )
    .map_err(PyValueError::new_err)
}
