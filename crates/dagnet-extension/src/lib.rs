//! Standalone entry point for the same bindings embedded hosts register.

use pyo3::prelude::*;

#[pymodule]
fn _native(module: &Bound<'_, PyModule>) -> PyResult<()> {
    dagnet_python::runtime::main::register::register(module)
}
