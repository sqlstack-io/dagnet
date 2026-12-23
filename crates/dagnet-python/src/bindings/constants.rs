//! Dagnet's own host for the shared bindings.

use crate::bindings::_helpers::python::host::{dagnet_entry, ignore_output, no_wait, project_base};
use crate::bindings::models::BindingHost;
use dagnet_core::diagnostic_routing::constants::DAGNET_DIAGNOSTIC_NAMES;

/// Resolve Dagnet's runtime classes and keep compute logs and output local.
pub const DAGNET_HOST: BindingHost = BindingHost {
    entry: dagnet_entry,
    invocation_context_env: "DAGNET_INVOCATION_CONTEXT",
    output_thread_name: "dagnet-output-exporter",
    worker_attribute: "_dagnet_output_capture_worker",
    uncaptured_thread_attribute: "_dagnet_output_capture_worker",
    interpreter_exit: no_wait,
    log_base: project_base,
    accepted_output: ignore_output,
    output_room: no_wait,
    product_name: "Dagnet",
    diagnostics: DAGNET_DIAGNOSTIC_NAMES,
};

/// Classes each host owns: `__module__`, `repr` and pickling by reference name the host's module.
pub(crate) const SHARED_CLASSES: [&str; 3] = [
    "LocalFilesystemComputeLogStorage",
    "OutputCaptureDispatcher",
    "OutputDeliveryWorker",
];
