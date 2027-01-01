//! Local builds use the same writer as the server without opening a server database.
use crate::bindings::_helpers::python::store::HOST;
use dagnet_store::migrations::{constants::LOCAL_RESULTS_SCHEMA, main::migrate::migrate};
use dagnet_store::results::{main::append_result::append_result, models::ResultReceipt};
use dagnet_store::store::{
    errors::ControlError,
    main::{open_store_with::open_store_with, write::write},
    models::ControlStore,
};
use pyo3::{PyResult, Python, exceptions::PyValueError, pyclass, pymethods};
use std::path::PathBuf;
use tokio::runtime::{Builder, Runtime};

#[pyclass(frozen)]
pub(crate) struct LocalResults {
    runtime: Runtime,
    store: ControlStore,
}

#[pymethods]
impl LocalResults {
    #[new]
    fn new(py: Python<'_>, database: PathBuf) -> PyResult<Self> {
        if !database.is_absolute() {
            return Err(PyValueError::new_err("expected an absolute SQLite path"));
        }
        let path = database
            .to_str()
            .ok_or_else(|| PyValueError::new_err("invalid SQLite path"))?;
        py.detach(|| {
            let runtime = Builder::new_current_thread().enable_all().build()?;
            let store = runtime
                .block_on(async {
                    let store = open_store_with(path, HOST).await?;
                    migrate(&store, &LOCAL_RESULTS_SCHEMA).await?;
                    Ok::<_, ControlError>(store)
                })
                .map_err(|error| PyValueError::new_err(error.to_string()))?;
            Ok(Self { runtime, store })
        })
    }

    fn append(&self, py: Python<'_>, receipt: &str) -> PyResult<bool> {
        py.detach(|| {
            let result: ResultReceipt = serde_json::from_str(receipt)
                .map_err(|error| PyValueError::new_err(error.to_string()))?;
            if result.location_id.is_some() || result.snapshot_id.is_some() {
                return Err(PyValueError::new_err(
                    "local results cannot claim a server location",
                ));
            }
            self.runtime
                .block_on(write(&self.store, |tx| append_result(tx, &result)))
                .map_err(|error| PyValueError::new_err(error.to_string()))
        })
    }
}
