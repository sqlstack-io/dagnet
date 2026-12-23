//! Access Python dataclasses lazily, after the extension has finished importing.

use pyo3::exceptions::PyTypeError;
use pyo3::prelude::{
    Bound, PyAny, PyAnyMethods, PyDictMethods, PyErr, PyModule, PyModuleMethods, PyResult, Python,
};
use pyo3::types::{PyCFunction, PyDict, PyString};

/// Stop cyclic Python containers before they exhaust a native thread stack.
pub(crate) const MAX_VALUE_DEPTH: usize = 64;

pub(crate) const INVOCATION_CONTEXT_ENV: &str = "DAGNET_INVOCATION_CONTEXT";

pub(crate) fn imported<'py>(
    py: Python<'py>,
    module: &str,
    name: &str,
) -> PyResult<Bound<'py, PyAny>> {
    py.import(module)?.getattr(name)
}

pub(crate) fn host_entry<'py>(py: Python<'py>, name: &str) -> PyResult<Bound<'py, PyAny>> {
    let module = match name {
        "DiagnosticLogToJson" => {
            return imported(
                py,
                "dagnet.runtime.observability._helpers.observability",
                "diagnostic_log_to_json",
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
pub(crate) struct KeywordArguments<'py> {
    values: Bound<'py, PyDict>,
}

impl<'py> KeywordArguments<'py> {
    /// Accept `options` for `function`, rejecting missing `required` and unknown names.
    pub(crate) fn read(
        py: Python<'py>,
        function: &str,
        options: Option<Bound<'py, PyDict>>,
        (required, optional): (&[&str], &[&str]),
    ) -> PyResult<Self> {
        let values: Bound<'py, PyDict> = options.unwrap_or_else(|| PyDict::new(py));
        for name in values.keys() {
            let name: String = name.extract()?;
            if !required.contains(&name.as_str()) && !optional.contains(&name.as_str()) {
                return Err(PyTypeError::new_err(format!(
                    "{function}() got an unexpected keyword argument '{name}'"
                )));
            }
        }
        for name in required {
            if !values.contains(*name)? {
                return Err(PyTypeError::new_err(format!(
                    "{function}() missing 1 required keyword-only argument: '{name}'"
                )));
            }
        }
        Ok(Self { values })
    }

    /// Whether the argument `name` was passed.
    pub(crate) fn contains(&self, name: &str) -> PyResult<bool> {
        self.values.contains(name)
    }

    /// The argument `name`, or `None` when it was not passed.
    pub(crate) fn optional(&self, name: &str) -> PyResult<Option<Bound<'py, PyAny>>> {
        self.values.get_item(name)
    }

    pub(crate) fn value(&self, name: &str) -> PyResult<Bound<'py, PyAny>> {
        let py: Python<'py> = self.values.py();
        Ok(self
            .values
            .get_item(name)?
            .unwrap_or_else(|| py.None().into_bound(py)))
    }
}
