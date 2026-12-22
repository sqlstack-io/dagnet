use crate::bindings::_helpers::{compute_logs, lifecycle_events, output_capture};
use crate::bindings::_helpers::{
    diagnostics::{log_records, redaction},
    python::bridge,
};
use dagnet_core::command_output::constants::{COMMAND_OUTPUT_RECORD_TYPE, CURRENT_SCHEMA_VERSION};
use pyo3::prelude::{Bound, PyModule, PyModuleMethods, PyResult, Python};
use pyo3::types::{PyDict, PyTuple};
use pyo3::{pyfunction, pymodule, wrap_pyfunction};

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
pub(crate) fn _native(module: &Bound<'_, PyModule>) -> PyResult<()> {
    dagnet_python::runtime::main::register::register(module)?;
    module.add(
        "_UI_ASSET_COUNT",
        crate::bindings::constants::UI_ASSETS.len(),
    )?;
    crate::bindings::_helpers::python::project::register(module)?;
    module.add_function(wrap_pyfunction!(
        crate::bindings::_helpers::python::environment::project_environment,
        module
    )?)?;
    module.add_function(wrap_pyfunction!(
        crate::bindings::_helpers::python::commands::dispatch_cli_arguments,
        module
    )?)?;
    module.add_function(wrap_pyfunction!(
        crate::bindings::_helpers::python::commands::effective_config_vars,
        module
    )?)?;
    module.add_function(wrap_pyfunction!(
        crate::bindings::_helpers::python::selection::asset_order,
        module
    )?)?;
    module.add_function(wrap_pyfunction!(
        crate::bindings::_helpers::python::snapshot::save_snapshot,
        module
    )?)?;
    module.add_function(wrap_pyfunction!(retry_policy_exceptions, module)?)?;
    module.add(
        "COMPUTE_LOG_FORMAT_VERSION",
        dagnet_core::compute_logs::constants::COMPUTE_LOG_FORMAT_VERSION,
    )?;
    module.add(
        "MAX_READ_BYTES",
        dagnet_core::compute_logs::constants::MAX_READ_BYTES,
    )?;
    module.add_class::<crate::bindings::_helpers::python::publication::PublicationClient>()?;
    module.add_class::<crate::bindings::_helpers::python::verdicts::BuildVerdicts>()?;
    module.add_class::<compute_logs::storage::LocalFilesystemComputeLogStorage>()?;
    module.add("COMMAND_OUTPUT_RECORD_TYPE", COMMAND_OUTPUT_RECORD_TYPE)?;
    module.add(
        "CURRENT_COMMAND_OUTPUT_SCHEMA_VERSION",
        CURRENT_SCHEMA_VERSION,
    )?;
    output_capture::register_records::register_records(module)?;
    output_capture::register_dispatcher::register_dispatcher(module)?;
    lifecycle_events::register_catalog::register_catalog(module)?;
    lifecycle_events::register_envelopes::register_envelopes(module)?;
    lifecycle_events::register_validation::register_validation(module)?;
    use dagnet_core::diagnostic_routing::constants::{SQL_PRIVATE_RECORD_FIELD, SQL_TEXT_FIELD};
    module.add("SQL_TEXT_FIELD", SQL_TEXT_FIELD)?;
    module.add("SQL_PRIVATE_RECORD_FIELD", SQL_PRIVATE_RECORD_FIELD)?;
    log_records::register(module)?;
    redaction::register(module)
}
