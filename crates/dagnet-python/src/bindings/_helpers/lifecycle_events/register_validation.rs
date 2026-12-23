//! Register the validation functions and classes.

use crate::bindings::_helpers::lifecycle_events::validation::execution_identity_check;
use crate::bindings::_helpers::lifecycle_events::validation::frozen_json;
use crate::bindings::_helpers::lifecycle_events::validation::schema_version_check;
use crate::bindings::_helpers::python::bridge::add_functions;
use pyo3::prelude::{Bound, PyModule, PyResult};
use pyo3::wrap_pyfunction;

/// Register the validation functions and classes.
pub(crate) fn register_validation(module: &Bound<'_, PyModule>) -> PyResult<()> {
    add_functions(
        module,
        [
            wrap_pyfunction!(schema_version_check, module)?,
            wrap_pyfunction!(frozen_json, module)?,
            wrap_pyfunction!(execution_identity_check, module)?,
        ],
    )?;
    Ok(())
}
