//! The host the shared bindings were registered with, and Dagnet's defaults.

use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use pyo3::prelude::{Bound, PyAny, PyResult, Python};

use crate::bindings::_helpers::python::bridge::imported;
use crate::bindings::constants::DAGNET_HOST;
use crate::bindings::models::BindingHost;

static HOST: OnceLock<&'static BindingHost> = OnceLock::new();

/// Keep the first host registered; one extension module hosts the bindings once.
pub(crate) fn install(host: &'static BindingHost) {
    HOST.get_or_init(|| host);
}

pub(crate) fn host() -> &'static BindingHost {
    HOST.get().copied().unwrap_or(&DAGNET_HOST)
}

pub(crate) fn dagnet_entry<'py>(py: Python<'py>, name: &str) -> PyResult<Bound<'py, PyAny>> {
    let module = match name {
        "DiagnosticLogToJson" => {
            return imported(
                py,
                "dagnet.runtime.observability._helpers.observability",
                "diagnostic_log_to_json",
            );
        }
        "SqlPrivateRecordMarker" => {
            return imported(
                py,
                "dagnet.diagnostics.constants",
                "SQL_PRIVATE_RECORD_MARKER",
            );
        }
        "DiagnosticLog" => "dagnet.runtime.observability.models",
        "ObservabilityValidationError" => "dagnet.runtime.observability.exceptions",
        "OutputCaptureInputError" | "CommandOutputValidationError" => {
            "dagnet.runtime.output_capture.exceptions"
        }
        "CommandOutputStream" | "OutputRecordPriority" => "dagnet.runtime.output_capture.types",
        "CommandOutputRecord" | "CommandOutputCaptureSummary" => {
            "dagnet.runtime.output_capture.models"
        }
        "ComputeLogStream" => "dagnet.runtime.compute_logs.types",
        _ if name.ends_with("Error") => "dagnet.runtime.compute_logs.exceptions",
        _ => "dagnet.runtime.compute_logs.models",
    };
    imported(py, module, name)
}

pub(crate) fn project_base(project_dir: &Path) -> PathBuf {
    project_dir.to_path_buf()
}

pub(crate) fn ignore_output(
    _sink: Option<&Bound<'_, PyAny>>,
    _invocation: &str,
    _stream: usize,
    _data: &[u8],
) {
}

pub(crate) fn no_wait() {}
