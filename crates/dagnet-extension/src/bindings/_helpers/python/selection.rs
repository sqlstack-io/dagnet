//! Resolve parsed selector parts against a discovered asset graph.

use pyo3::exceptions::PyValueError;
use pyo3::prelude::{PyResult, pyfunction};
use std::collections::{HashMap, HashSet};

#[pyfunction]
pub(crate) fn asset_order(
    parents: Vec<(String, Vec<String>)>,
    tags: HashMap<String, Vec<String>>,
    checks: HashSet<String>,
    selectors: (&str, &str, bool),
) -> PyResult<Vec<String>> {
    dagnet_planner::plan::main::asset_order::asset_order(parents, tags, checks, selectors)
        .map_err(PyValueError::new_err)
}
