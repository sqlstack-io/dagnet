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

#[pyfunction]
fn selection_json(text: &str) -> String {
    dagnet_selector_syntax::selector::main::selection_json::selection_json(text)
}

#[pyfunction]
fn save_snapshot(
    project: std::path::PathBuf,
    root: std::path::PathBuf,
    ids: (&str, &str),
    paths: Vec<std::path::PathBuf>,
) -> PyResult<std::path::PathBuf> {
    use dagnet_cli::snapshot_files::main::{
        snapshot_copy::snapshot_copy, write_snapshot_files::write_snapshot_files,
    };
    use pyo3::exceptions::PyValueError;
    use std::path::Component;
    let parse = |id: &str| {
        uuid::Uuid::parse_str(id).map_err(|_| PyValueError::new_err("Invalid snapshot identity"))
    };
    let ids = (parse(ids.0)?, parse(ids.1)?);
    if paths.iter().any(|path| {
        path.components()
            .any(|part| !matches!(part, Component::Normal(_)))
    }) {
        return Err(PyValueError::new_err("Expected a relative snapshot file"));
    }
    write_snapshot_files(
        (&project, &root),
        ids,
        paths.into_iter().map(|path| (path, ())),
        |_, ()| true,
    )?;
    snapshot_copy(&root, ids).ok_or_else(|| PyValueError::new_err("Missing snapshot copy"))
}

#[pymodule]
pub(crate) fn _native(module: &Bound<'_, PyModule>) -> PyResult<()> {
    dagnet_python::runtime::main::register::register(module)?;
    module.add_function(wrap_pyfunction!(save_snapshot, module)?)?;
    module.add_function(wrap_pyfunction!(selection_json, module)?)?;
    module.add_function(wrap_pyfunction!(retry_policy_exceptions, module)?)?;
    module.add(
        "MAX_READ_BYTES",
        dagnet_core::compute_logs::constants::MAX_READ_BYTES,
    )?;
    module.add_class::<compute_logs::storage::LocalFilesystemComputeLogStorage>()?;
    module.add_class::<crate::bindings::_helpers::python::resources::LocalWorker>()?;
    module.add_class::<crate::bindings::_helpers::python::remote_worker::RemoteWorker>()?;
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
