//! Secret-safe diagnostic text and structured logging field values.

use dagnet_core::redaction::main::redact_text::redact_text;
use dagnet_core::redaction::main::secret_field_name::secret_field_name;
use pyo3::prelude::{Bound, PyAny, PyAnyMethods, PyModule, PyResult, Python};
use pyo3::pyfunction;
use pyo3::types::{
    PyBool, PyDict, PyDictMethods, PyFloat, PyInt, PyList, PyString, PyStringMethods, PyTuple,
    PyTypeMethods,
};
use pyo3::wrap_pyfunction;

use crate::bindings::_helpers::python::bridge::add_functions;
use crate::bindings::_helpers::python::bridge::imported;
use crate::bindings::_helpers::python::bridge::mapping_items;

const REDACTED: &str = "[REDACTED]";

/// Obvious named secrets and URI passwords redacted from diagnostic text.
#[pyfunction]
#[pyo3(signature = (value))]
fn redact_diagnostic_text(value: &str) -> String {
    redact_text(value)
}

fn redacted_mapping<'py>(
    ancestors: &[usize],
    value: &Bound<'py, PyAny>,
) -> PyResult<Bound<'py, PyAny>> {
    let py: Python<'py> = value.py();
    let redacted: Bound<'py, PyDict> = PyDict::new(py);
    for item in mapping_items(value)?.try_iter()? {
        let (key, item): (Bound<'py, PyAny>, Bound<'py, PyAny>) = item?.extract()?;
        let name: String = key.str()?.extract()?;
        redacted.set_item(&name, redact_at(&name, &item, ancestors)?)?;
    }
    Ok(redacted.into_any())
}

/// A persistence-safe value for one structured logging field.
pub(crate) fn redacted_value<'py>(
    name: &str,
    value: &Bound<'py, PyAny>,
) -> PyResult<Bound<'py, PyAny>> {
    redact_at(name, value, &[])
}

fn redact_at<'py>(
    name: &str,
    value: &Bound<'py, PyAny>,
    ancestors: &[usize],
) -> PyResult<Bound<'py, PyAny>> {
    let py: Python<'py> = value.py();
    let id = value.as_ptr() as usize;
    if ancestors.len() >= crate::bindings::_helpers::python::bridge::MAX_VALUE_DEPTH
        || ancestors.contains(&id)
        || secret_field_name(name)
    {
        return Ok(PyString::new(py, REDACTED).into_any());
    }
    if let Ok(text) = value.cast::<PyString>() {
        return Ok(PyString::new(py, &redact_text(text.to_str()?)).into_any());
    }
    let scalar: bool = value.is_none()
        || value.is_instance_of::<PyBool>()
        || value.is_instance_of::<PyInt>()
        || value.is_instance_of::<PyFloat>();
    if scalar {
        return Ok(value.clone());
    }
    if value.is_instance(&imported(py, "collections.abc", "Mapping")?)? {
        let mut path = ancestors.to_vec();
        path.push(id);
        return redacted_mapping(&path, value);
    }
    if value.is_instance_of::<PyList>() || value.is_instance_of::<PyTuple>() {
        let mut path = ancestors.to_vec();
        path.push(id);
        let items: Vec<Bound<'py, PyAny>> = value
            .try_iter()?
            .map(|item| redact_at(name, &item?, &path))
            .collect::<PyResult<_>>()?;
        return Ok(PyList::new(py, items)?.into_any());
    }
    let rendered: PyResult<String> = value.str().and_then(|text| text.extract());
    Ok(match rendered {
        Ok(text) => PyString::new(py, &redact_text(&text)).into_any(),
        Err(_) => {
            let type_name: String = value.get_type().name()?.extract()?;
            PyString::new(py, &format!("<{type_name}>")).into_any()
        }
    })
}

/// A persistence-safe value for one structured logging field.
#[pyfunction]
#[pyo3(signature = (*, name, value))]
fn redact_diagnostic_value<'py>(
    name: &str,
    value: &Bound<'py, PyAny>,
) -> PyResult<Bound<'py, PyAny>> {
    redacted_value(name, value)
}

pub(crate) fn register(module: &Bound<'_, PyModule>) -> PyResult<()> {
    add_functions(
        module,
        [
            wrap_pyfunction!(redact_diagnostic_text, module)?,
            wrap_pyfunction!(redact_diagnostic_value, module)?,
        ],
    )?;
    Ok(())
}
