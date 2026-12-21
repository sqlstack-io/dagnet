//! Register the envelopes functions and classes.

use crate::bindings::_helpers::lifecycle_events::envelopes::diagnostic_log_check;
use crate::bindings::_helpers::lifecycle_events::envelopes::invocation_sequence_check;
use crate::bindings::_helpers::lifecycle_events::envelopes::lifecycle_event_check;
use crate::bindings::_helpers::lifecycle_events::envelopes::producer_check;
use crate::bindings::_helpers::lifecycle_events::envelopes::run_bounds_check;
use crate::bindings::_helpers::lifecycle_events::envelopes::validated_operation_hook_fields;
use crate::bindings::_helpers::lifecycle_events::envelopes::validated_operation_metadata;
use crate::bindings::_helpers::python::bridge::add_functions;
use pyo3::prelude::{Bound, PyModule, PyResult};
use pyo3::wrap_pyfunction;

/// Register the envelopes functions and classes.
pub(crate) fn register_envelopes(module: &Bound<'_, PyModule>) -> PyResult<()> {
    add_functions(
        module,
        [
            wrap_pyfunction!(lifecycle_event_check, module)?,
            wrap_pyfunction!(invocation_sequence_check, module)?,
            wrap_pyfunction!(diagnostic_log_check, module)?,
            wrap_pyfunction!(run_bounds_check, module)?,
            wrap_pyfunction!(validated_operation_metadata, module)?,
            wrap_pyfunction!(validated_operation_hook_fields, module)?,
            wrap_pyfunction!(producer_check, module)?,
        ],
    )?;
    Ok(())
}
