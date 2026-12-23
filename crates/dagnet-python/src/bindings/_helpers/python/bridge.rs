//! Access Python dataclasses lazily, after the extension has finished importing.

use pyo3::prelude::{
    Bound, PyAny, PyAnyMethods, PyDictMethods, PyErr, PyModule, PyModuleMethods, PyResult, Python,
};
use pyo3::types::{PyCFunction, PyDict, PyString};

use crate::bindings::_helpers::python::host::host;

/// Stop cyclic Python containers before they exhaust a native thread stack.
pub(crate) const MAX_VALUE_DEPTH: usize = 64;

pub(crate) fn imported<'py>(
    py: Python<'py>,
    module: &str,
    name: &str,
) -> PyResult<Bound<'py, PyAny>> {
    py.import(module)?.getattr(name)
}

pub(crate) fn host_entry<'py>(py: Python<'py>, name: &str) -> PyResult<Bound<'py, PyAny>> {
    (host().entry)(py, name)
}

pub(crate) fn host_error(py: Python<'_>, name: &str, message: &str) -> PyErr {
    match host_entry(py, name).and_then(|class| class.call1((message,))) {
        Ok(value) => PyErr::from_value(value),
        Err(error) => error,
    }
}

pub(crate) fn field<'py>(value: &Bound<'py, PyAny>, name: &str) -> PyResult<Bound<'py, PyAny>> {
    value.getattr(name)
}

pub(crate) fn mapping_items<'py>(value: &Bound<'py, PyAny>) -> PyResult<Bound<'py, PyAny>> {
    value.call_method0("items")
}

pub(crate) fn mapping_get<'py>(
    value: &Bound<'py, PyAny>,
    key: &str,
) -> PyResult<Bound<'py, PyAny>> {
    value.call_method1("get", (key,))
}

pub(crate) fn call_with<'py>(
    callable: &Bound<'py, PyAny>,
    pairs: &[(&str, Bound<'py, PyAny>)],
) -> PyResult<Bound<'py, PyAny>> {
    let kwargs = PyDict::new(callable.py());
    for (key, value) in pairs {
        kwargs.set_item(key, value)?;
    }
    callable.call((), Some(&kwargs))
}
pub(crate) fn optional_text(value: &Bound<'_, PyAny>) -> PyResult<Option<String>> {
    if value.is_instance_of::<PyString>() {
        return Ok(Some(value.extract()?));
    }
    Ok(None)
}
pub(crate) fn add_functions<'py>(
    module: &Bound<'py, PyModule>,
    functions: impl IntoIterator<Item = Bound<'py, PyCFunction>>,
) -> PyResult<()> {
    for function in functions {
        module.add_function(function)?;
    }
    Ok(())
}
