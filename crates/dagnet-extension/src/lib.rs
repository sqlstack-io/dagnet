//! Standalone bindings. Embedding hosts register only the shared authoring primitives.

mod bridge;
mod compute_logs {
    mod conversion;
    pub(crate) mod storage;
}
mod lifecycle_events;
mod log_records;
mod output_capture;
mod redaction;
mod text;
mod text_units;

use dagnet_core::command_output::constants::{COMMAND_OUTPUT_RECORD_TYPE, CURRENT_SCHEMA_VERSION};
use pyo3::prelude::*;
use pyo3::types::{PyDict, PyTuple};

#[pyfunction(signature = (**options))]
fn retry_policy_exceptions<'py>(
    py: Python<'py>,
    options: Option<Bound<'py, PyDict>>,
) -> PyResult<Bound<'py, PyTuple>> {
    let options = bridge::KeywordArguments::read(
        py,
        "retry_policy_exceptions",
        options,
        (
            &[
                "max_attempts",
                "retry_on",
                "initial_delay_seconds",
                "backoff_multiplier",
                "max_delay_seconds",
                "max_elapsed_seconds",
            ],
            &[],
        ),
    )?;
    dagnet_python::runtime::main::retry_exceptions::retry_exceptions(
        py,
        |name| options.value(name),
        |message| pyo3::exceptions::PyValueError::new_err(message.to_owned()),
    )
}

#[pymodule]
fn _native(module: &Bound<'_, PyModule>) -> PyResult<()> {
    dagnet_python::runtime::main::register::register(module)?;
    module.add_function(wrap_pyfunction!(retry_policy_exceptions, module)?)?;
    module.add(
        "MAX_READ_BYTES",
        dagnet_core::compute_logs::constants::MAX_READ_BYTES,
    )?;
    module.add_class::<compute_logs::storage::LocalFilesystemComputeLogStorage>()?;
    module.add("COMMAND_OUTPUT_RECORD_TYPE", COMMAND_OUTPUT_RECORD_TYPE)?;
    module.add(
        "CURRENT_COMMAND_OUTPUT_SCHEMA_VERSION",
        CURRENT_SCHEMA_VERSION,
    )?;
    output_capture::main::register_records::register_records(module)?;
    output_capture::main::register_dispatcher::register_dispatcher(module)?;
    lifecycle_events::main::register_catalog::register_catalog(module)?;
    lifecycle_events::main::register_envelopes::register_envelopes(module)?;
    lifecycle_events::main::register_validation::register_validation(module)?;
    use dagnet_core::diagnostic_routing::constants::{SQL_PRIVATE_RECORD_FIELD, SQL_TEXT_FIELD};
    module.add("SQL_TEXT_FIELD", SQL_TEXT_FIELD)?;
    module.add("SQL_PRIVATE_RECORD_FIELD", SQL_PRIVATE_RECORD_FIELD)?;
    log_records::register(module)?;
    redaction::register(module)
}
