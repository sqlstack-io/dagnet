//! Command-output text and JSON values across the Python boundary.

use crate::bindings::_helpers::python::bridge::host_error;
use dagnet_core::json::models::{JsonInteger, JsonValue};
use pyo3::IntoPyObjectExt;
use pyo3::exceptions::PyValueError;
use pyo3::prelude::{Bound, PyAny, PyAnyMethods, PyErr, PyResult, Python};
use pyo3::types::{
    PyBool, PyDict, PyDictMethods, PyFloat, PyInt, PyList, PyString, PyStringMethods, PyTuple,
    PyTypeMethods,
};

use crate::bindings::_helpers::python::bridge::imported;
use crate::bindings::_helpers::python::bridge::mapping_items;
use crate::bindings::_helpers::python::text::text;

/// The exception class `name` of the output capture exceptions module, raised with `message`.
pub(crate) fn output_error(py: Python<'_>, name: &str, message: &str) -> PyErr {
    host_error(py, name, message)
}

/// `CommandOutputValidationError(message)`.
pub(crate) fn validation_error(py: Python<'_>, message: &str) -> PyErr {
    output_error(py, "CommandOutputValidationError", message)
}

fn type_name(value: &Bound<'_, PyAny>) -> PyResult<String> {
    Ok(value.get_type().name()?.to_string())
}

/// `freeze_command_output_json`: validate and recursively freeze a JSON-compatible value.
pub(crate) fn freeze<'py>(value: &Bound<'py, PyAny>, path: &str) -> PyResult<Bound<'py, PyAny>> {
    freeze_at(value, path, 0)
}

fn freeze_at<'py>(
    value: &Bound<'py, PyAny>,
    path: &str,
    depth: usize,
) -> PyResult<Bound<'py, PyAny>> {
    if depth >= crate::bindings::_helpers::python::bridge::MAX_VALUE_DEPTH {
        return Err(validation_error(
            value.py(),
            "command output nesting too deep",
        ));
    }
    let py: Python<'py> = value.py();
    if value.is_none()
        || value.is_instance_of::<PyString>()
        || value.is_instance_of::<PyBool>()
        || value.is_instance_of::<PyInt>()
    {
        return Ok(value.clone());
    }
    if value.is_instance_of::<PyFloat>() {
        if !value.extract::<f64>()?.is_finite() {
            return Err(validation_error(
                py,
                &format!("{path} must not contain NaN or infinity"),
            ));
        }
        return Ok(value.clone());
    }
    if value.is_instance(&imported(py, "collections.abc", "Mapping")?)? {
        let frozen: Bound<'py, PyDict> = PyDict::new(py);
        for item in mapping_items(value)?.try_iter()? {
            let (key, item): (Bound<'py, PyAny>, Bound<'py, PyAny>) = item?.extract()?;
            let Ok(key_text) = key.cast::<PyString>() else {
                return Err(validation_error(
                    py,
                    &format!("{path} keys must be strings"),
                ));
            };
            let child = format!("{path}.{}", key_text.to_cow()?);
            frozen.set_item(&key, freeze_at(&item, &child, depth + 1)?)?;
        }
        return imported(py, "types", "MappingProxyType")?.call1((frozen,));
    }
    if value.is_instance_of::<PyList>() || value.is_instance_of::<PyTuple>() {
        let mut items: Vec<Bound<'py, PyAny>> = Vec::new();
        for (index, item) in value.try_iter()?.enumerate() {
            items.push(freeze_at(&item?, &format!("{path}[{index}]"), depth + 1)?);
        }
        return Ok(PyTuple::new(py, items)?.into_any());
    }
    Err(validation_error(
        py,
        &format!(
            "{path} contains non-JSON value of type {}",
            type_name(value)?
        ),
    ))
}

/// A frozen command-output JSON value for the native emitter.
pub(crate) fn json_value(value: &Bound<'_, PyAny>) -> PyResult<JsonValue> {
    encode_at(value, 0)
}

fn encode_at(value: &Bound<'_, PyAny>, depth: usize) -> PyResult<JsonValue> {
    if depth >= crate::bindings::_helpers::python::bridge::MAX_VALUE_DEPTH {
        return Err(validation_error(
            value.py(),
            "command output nesting too deep",
        ));
    }
    if value.is_none() {
        return Ok(JsonValue::Null);
    }
    if let Ok(flag) = value.cast::<PyBool>() {
        return Ok(JsonValue::Bool(flag.is_truthy()?));
    }
    if value.is_instance_of::<PyInt>() {
        let decimal: String = value.str()?.extract()?;
        return JsonInteger::parse(&decimal)
            .map(JsonValue::Integer)
            .ok_or_else(|| PyValueError::new_err("command output integer is not JSON"));
    }
    if value.is_instance_of::<PyFloat>() {
        return Ok(JsonValue::Float(value.extract::<f64>()?));
    }
    if let Ok(string) = value.cast::<PyString>() {
        return text(string);
    }
    if value.is_instance_of::<PyTuple>() || value.is_instance_of::<PyList>() {
        let mut items: Vec<JsonValue> = Vec::new();
        for item in value.try_iter()? {
            items.push(encode_at(&item?, depth + 1)?);
        }
        return Ok(JsonValue::Array(items));
    }
    let mut entries: Vec<(String, JsonValue)> = Vec::new();
    for item in mapping_items(value)?.try_iter()? {
        let (key, item): (String, Bound<'_, PyAny>) = item?.extract()?;
        entries.push((key, encode_at(&item, depth + 1)?));
    }
    Ok(JsonValue::Object(entries))
}

/// `value` as an `int` other than `bool`, saturated to `i64`, or `None`.
pub(crate) fn plain_int(value: &Bound<'_, PyAny>) -> Option<i64> {
    if value.is_instance_of::<PyBool>() || !value.is_instance_of::<PyInt>() {
        return None;
    }
    let saturated = match value.gt(0) {
        Ok(true) => i64::MAX,
        _ => i64::MIN,
    };
    Some(value.extract::<i64>().unwrap_or(saturated))
}

/// A Rust value as a Python object.
pub(crate) fn object<'py, T: IntoPyObjectExt<'py>>(
    py: Python<'py>,
    value: T,
) -> PyResult<Bound<'py, PyAny>> {
    value.into_bound_py_any(py)
}
