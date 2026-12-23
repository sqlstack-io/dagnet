//! Add the capture classes and run `stop_output_capture_threads` at interpreter exit.

use crate::bindings::_helpers::output_capture::dispatcher::OutputCaptureDispatcher;
use crate::bindings::_helpers::output_capture::dispatcher::OutputDeliveryWorker;
use crate::bindings::_helpers::output_capture::dispatcher::stop_output_capture_threads;
use crate::bindings::_helpers::python::bridge::imported;
use pyo3::prelude::{Bound, PyAnyMethods, PyModule, PyModuleMethods, PyResult, wrap_pyfunction};

/// Add the capture classes and run `stop_output_capture_threads` at interpreter exit.
pub(crate) fn register_dispatcher(module: &Bound<'_, PyModule>) -> PyResult<()> {
    let hook = wrap_pyfunction!(stop_output_capture_threads, module)?;
    module.add_function(hook.clone())?;
    imported(module.py(), "atexit", "register")?.call1((hook,))?;
    module.add_class::<OutputCaptureDispatcher>()?;
    module.add_class::<OutputDeliveryWorker>()
}
