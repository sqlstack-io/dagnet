//! Register the records functions and classes.

use crate::bridge::add_functions;
use crate::output_capture::_helpers::records::command_output_from_json;
use crate::output_capture::_helpers::records::command_output_to_json;
use crate::output_capture::_helpers::records::freeze_command_output_record;
use crate::output_capture::_helpers::records::invocation_context_from_environment;
use pyo3::prelude::{Bound, PyModule, PyResult};
use pyo3::wrap_pyfunction;

/// Register the records functions and classes.
pub(crate) fn register_records(module: &Bound<'_, PyModule>) -> PyResult<()> {
    add_functions(
        module,
        [
            wrap_pyfunction!(freeze_command_output_record, module)?,
            wrap_pyfunction!(command_output_to_json, module)?,
            wrap_pyfunction!(command_output_from_json, module)?,
            wrap_pyfunction!(invocation_context_from_environment, module)?,
        ],
    )?;
    Ok(())
}
