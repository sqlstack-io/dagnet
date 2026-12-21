//! Release the interpreter during network I/O so other tasks can renew their claims.

use dagnet_control::resources::models::{Completion, Heartbeat};
use dagnet_worker::connection::main::connect_worker::connect_worker;
use dagnet_worker::connection::models::WorkerConnection;
use pyo3::exceptions::PyValueError;
use pyo3::prelude::{PyErr, PyResult, Python, pyclass, pymethods};
use tokio::runtime::{Builder, Runtime};
use uuid::Uuid;

#[pyclass(module = "dagnet._native")]
pub(crate) struct RemoteWorker {
    runtime: Runtime,
    connection: WorkerConnection,
}

#[pymethods]
impl RemoteWorker {
    #[new]
    fn new(py: Python<'_>, origin: &str, token: &str, identity: &str) -> PyResult<Self> {
        let runtime = Builder::new_current_thread().enable_all().build()?;
        let id = Uuid::parse_str(identity).map_err(invalid)?;
        let connection = py
            .detach(|| runtime.block_on(connect_worker(origin, token, id)))
            .map_err(invalid)?;
        Ok(Self {
            runtime,
            connection,
        })
    }

    fn heartbeat(&self, py: Python<'_>, report: &str) -> PyResult<()> {
        let report: Heartbeat = serde_json::from_str(report).map_err(invalid)?;
        py.detach(|| self.runtime.block_on(self.connection.heartbeat(&report)))
            .map_err(invalid)
    }

    fn claim(&self, py: Python<'_>) -> PyResult<String> {
        let claim = py
            .detach(|| self.runtime.block_on(self.connection.claim()))
            .map_err(invalid)?;
        serde_json::to_string(&claim).map_err(invalid)
    }

    fn finish(&self, py: Python<'_>, completion: &str) -> PyResult<()> {
        let completion: Completion = serde_json::from_str(completion).map_err(invalid)?;
        py.detach(|| self.runtime.block_on(self.connection.finish(&completion)))
            .map_err(invalid)
    }

    fn deregister(&self, py: Python<'_>) -> PyResult<()> {
        py.detach(|| self.runtime.block_on(self.connection.deregister()))
            .map_err(invalid)
    }
}

fn invalid(error: impl std::fmt::Display) -> PyErr {
    PyValueError::new_err(error.to_string())
}
