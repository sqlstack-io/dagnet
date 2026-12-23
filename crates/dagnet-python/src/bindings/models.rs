//! What a host extension supplies to the shared bindings.

use std::path::{Path, PathBuf};

use pyo3::prelude::{Bound, PyAny, PyResult, Python};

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
}
