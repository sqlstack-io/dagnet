//! Install the compute log, command output, lifecycle event and diagnostic bindings on a host module.

use dagnet_core::command_output::constants::{COMMAND_OUTPUT_RECORD_TYPE, CURRENT_SCHEMA_VERSION};
use dagnet_core::compute_logs::constants::{COMPUTE_LOG_FORMAT_VERSION, MAX_READ_BYTES};
use dagnet_core::diagnostic_routing::constants::{SQL_PRIVATE_RECORD_FIELD, SQL_TEXT_FIELD};
use pyo3::prelude::{Bound, PyAny, PyAnyMethods, PyModule, PyModuleMethods, PyResult, Python};
use pyo3::types::{PyDict, PyTuple};
use pyo3::{pyfunction, wrap_pyfunction};

use crate::bindings::_helpers::compute_logs::storage::LocalFilesystemComputeLogStorage;
use crate::bindings::_helpers::diagnostics::{log_records, redaction};
use crate::bindings::_helpers::lifecycle_events::register_catalog::register_catalog;
use crate::bindings::_helpers::lifecycle_events::register_envelopes::register_envelopes;
use crate::bindings::_helpers::lifecycle_events::register_validation::register_validation;
use crate::bindings::_helpers::output_capture::register_dispatcher::register_dispatcher;
use crate::bindings::_helpers::output_capture::register_records::register_records;
use crate::bindings::_helpers::python::bridge::KeywordArguments;
use crate::bindings::_helpers::python::host::install;
use crate::bindings::constants::SHARED_CLASSES;
use crate::bindings::models::BindingHost;
use crate::runtime::main::retry_exceptions::retry_exceptions;

#[pyfunction(signature = (**options))]
fn retry_policy_exceptions<'py>(
    py: Python<'py>,
    options: Option<Bound<'py, PyDict>>,
) -> PyResult<Bound<'py, PyTuple>> {
    let options = KeywordArguments::read(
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
    retry_exceptions(
        py,
        |name| options.value(name),
        |message| pyo3::exceptions::PyValueError::new_err(message.to_owned()),
    )
}

/// Register every shared binding for `host`, so each host exposes the same Python surface.
pub fn register_bindings(module: &Bound<'_, PyModule>, host: &'static BindingHost) -> PyResult<()> {
    install(host);
    module.add_function(wrap_pyfunction!(retry_policy_exceptions, module)?)?;
    module.add("COMPUTE_LOG_FORMAT_VERSION", COMPUTE_LOG_FORMAT_VERSION)?;
    module.add("MAX_READ_BYTES", MAX_READ_BYTES)?;
    module.add_class::<LocalFilesystemComputeLogStorage>()?;
    module.add("COMMAND_OUTPUT_RECORD_TYPE", COMMAND_OUTPUT_RECORD_TYPE)?;
    module.add(
        "CURRENT_COMMAND_OUTPUT_SCHEMA_VERSION",
        CURRENT_SCHEMA_VERSION,
    )?;
    register_records(module)?;
    register_dispatcher(module)?;
    register_catalog(module)?;
    register_envelopes(module)?;
    register_validation(module)?;
    module.add("SQL_TEXT_FIELD", SQL_TEXT_FIELD)?;
    module.add("SQL_PRIVATE_RECORD_FIELD", SQL_PRIVATE_RECORD_FIELD)?;
    log_records::register(module)?;
    redaction::register(module)?;
    let home: Bound<'_, PyAny> = module.getattr("__name__")?;
    for class in SHARED_CLASSES {
        module.getattr(class)?.setattr("__module__", &home)?;
    }
    Ok(())
}
