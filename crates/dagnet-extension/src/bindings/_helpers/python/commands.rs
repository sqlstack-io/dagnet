//! Host the shared command routes in the installed interpreter.

use dagnet_cli::argv::models::{ArgvSettings, Namespace, Stream, Value};
use dagnet_cli::dispatch::constants::ASSET_ROUTES;
use dagnet_cli::dispatch::main::{
    registered_command::registered_command, selector_file_selectors::selector_file_selectors,
};
use dagnet_cli::dispatch::models::{Dispatch, Source};
use dagnet_cli::launcher::main::launch_assets::launch_assets;
use pyo3::exceptions::{PyRuntimeError, PyValueError};
use pyo3::prelude::{Bound, PyAnyMethods, PyDictMethods, PyResult, Python, pyfunction};
use pyo3::types::{PyDict, PyTuple};

#[pyfunction]
pub(crate) fn launch(
    py: Python<'_>,
    argv: Vec<String>,
    terminal: (i64, bool),
    handlers: &Bound<'_, PyDict>,
) -> PyResult<i64> {
    let (columns, use_color) = terminal;
    let outcome = launch_assets(argv, ArgvSettings { columns, use_color });
    let sys = py.import("sys")?;
    for (stream, text) in outcome.writes {
        let name = match stream {
            Stream::Stdout => "stdout",
            Stream::Stderr => "stderr",
        };
        sys.getattr(name)?.call_method1("write", (text,))?;
    }
    match outcome.parsed {
        Err(code) => Ok(code),
        Ok(namespace) => dispatch(py, namespace, handlers),
    }
}

fn dispatch(py: Python<'_>, args: Namespace, handlers: &Bound<'_, PyDict>) -> PyResult<i64> {
    let Value::Str(command) = args.value("command") else {
        return Err(PyValueError::new_err("Expected a command"));
    };
    let Dispatch::Run(route, _) = registered_command(&command, ASSET_ROUTES) else {
        return Err(PyValueError::new_err(format!("Unknown command: {command}")));
    };
    let fields = PyDict::new(py);
    for field in route.arguments {
        match field.source {
            Source::Attr(name) => match args.value(name) {
                Value::None => fields.set_item(field.name, py.None())?,
                Value::Str(value) => fields.set_item(field.name, value)?,
                Value::Bool(value) => fields.set_item(field.name, value)?,
                _ => return Err(PyRuntimeError::new_err(format!("Invalid {name}"))),
            },
            Source::TupleOf(name) => {
                fields.set_item(field.name, PyTuple::new(py, strings(&args, name))?)?
            }
            Source::Select => {
                let mut selected = strings(&args, "select");
                for path in strings(&args, "select_file") {
                    let text = std::fs::read_to_string(&path).map_err(|e| {
                        PyValueError::new_err(format!("cannot read selector file {path}: {e}"))
                    })?;
                    let selectors = selector_file_selectors(&text);
                    if selectors.is_empty() {
                        return Err(PyValueError::new_err(format!(
                            "Empty selector file: {path}"
                        )));
                    }
                    selected.extend(selectors);
                }
                fields.set_item(field.name, PyTuple::new(py, selected)?)?;
            }
            _ => return Err(PyRuntimeError::new_err("Invalid asset command route")),
        }
    }
    let handler = handlers
        .get_item(route.implementation)?
        .ok_or_else(|| PyRuntimeError::new_err("Missing command handler"))?;
    handler.call((), Some(&fields))?.extract()
}

fn strings(args: &Namespace, name: &str) -> Vec<String> {
    let Value::List(values) = args.value(name) else {
        return Vec::new();
    };
    values
        .into_iter()
        .filter_map(|value| match value {
            Value::Str(text) => Some(text),
            _ => None,
        })
        .collect()
}
