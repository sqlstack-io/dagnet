//! What a host extension supplies to the shared bindings.

use std::path::{Path, PathBuf};

use dagnet_core::diagnostic_routing::models::DiagnosticNames;
use pyo3::exceptions::PyTypeError;
use pyo3::prelude::{Bound, PyAny, PyAnyMethods, PyDictMethods, PyResult, Python};
use pyo3::types::{PyBool, PyDict};

/// The Python classes, names and output hooks a host gives the shared bindings.
#[derive(Debug)]
pub struct BindingHost {
    /// Resolve a host class or value, such as `CommandOutputRecord`, by its name.
    pub entry: for<'py> fn(Python<'py>, &str) -> PyResult<Bound<'py, PyAny>>,
    /// The environment variable that carries the invocation context as JSON.
    pub invocation_context_env: &'static str,
    /// The name of each command-output delivery thread.
    pub output_thread_name: &'static str,
    /// The attribute that marks a command-output delivery thread and holds its worker.
    pub worker_attribute: &'static str,
    /// The attribute that marks threads whose writes are never captured.
    pub uncaptured_thread_attribute: &'static str,
    /// Tell the host's native threads the interpreter is exiting.
    pub interpreter_exit: fn(),
    /// The directory compute logs resolve against, given the project directory.
    pub log_base: fn(&Path) -> PathBuf,
    /// See bytes a capture accepted, with its attached sink, while its lock keeps them in order.
    pub accepted_output: for<'py> fn(Option<&Bound<'py, PyAny>>, &str, usize, &[u8]),
    /// Wait, without the GIL, until the host has room for more stdout or stderr.
    pub output_room: fn(),
    /// The product name output messages use, such as `Dagnet` in "Dagnet output export dropped 3 record(s)".
    pub product_name: &'static str,
    /// The logger and record field names of the host's diagnostics; `producer` is also the lifecycle producer whose version the host supplies itself.
    pub diagnostics: DiagnosticNames,
}

/// Keyword-only arguments of a native entry point, checked as Python checks a signature.
#[derive(Debug)]
pub struct KeywordArguments<'py> {
    values: Bound<'py, PyDict>,
}

impl<'py> KeywordArguments<'py> {
    /// Accept `options` for `function`, rejecting missing `required` and unknown names.
    pub fn read(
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
    pub fn contains(&self, name: &str) -> PyResult<bool> {
        self.values.contains(name)
    }

    /// The argument `name`, or `None` when it was not passed.
    pub fn optional(&self, name: &str) -> PyResult<Option<Bound<'py, PyAny>>> {
        self.values.get_item(name)
    }

    /// The argument `name`, or `None` when it was not passed.
    pub fn value(&self, name: &str) -> PyResult<Bound<'py, PyAny>> {
        let py: Python<'py> = self.values.py();
        Ok(self
            .values
            .get_item(name)?
            .unwrap_or_else(|| py.None().into_bound(py)))
    }

    /// The argument `name` as a truth value, `False` when it was not passed.
    pub fn flag(&self, name: &str) -> PyResult<bool> {
        self.value(name)?.is_truthy()
    }

    /// The argument `name`, or `False` when it was not passed.
    pub fn value_or_false(&self, name: &str) -> PyResult<Bound<'py, PyAny>> {
        let py: Python<'py> = self.values.py();
        Ok(self
            .values
            .get_item(name)?
            .unwrap_or_else(|| PyBool::new(py, false).to_owned().into_any()))
    }

    /// Whether `name` was passed.
    pub fn passed(&self, name: &str) -> PyResult<bool> {
        self.values.contains(name)
    }
}
