//! The CLI and location use the same authenticated origin and refusal handling as a worker.

use dagnet_api::api::main::{client_response::client_response, connect_client::connect_client};
use dagnet_api::api::models::{ClientRelease, ControlClient};
use pyo3::exceptions::PyValueError;
use pyo3::prelude::{PyErr, PyResult, Python, pyclass, pymethods};
use serde_json::Value;
use tokio::runtime::{Builder, Runtime};
const HTTPS: &str = "https";

#[pyclass(module = "dagnet._native")]
pub(crate) struct PublicationClient {
    runtime: Runtime,
    connection: ControlClient,
}

#[pymethods]
impl PublicationClient {
    #[new]
    fn new(origin: &str, credential: &str, location: &str, target: &str) -> PyResult<Self> {
        let mut connection = connect_client(
            origin,
            credential,
            ClientRelease {
                header: "x-dagnet-version",
                version: Some(env!("CARGO_PKG_VERSION")),
            },
        )
        .map_err(invalid)?;
        if connection.base_url.scheme() != HTTPS
            && !matches!(
                connection.base_url.host_str(),
                Some("localhost" | "127.0.0.1" | "[::1]")
            )
        {
            return Err(PyValueError::new_err("Snapshot publication requires HTTPS"));
        }
        let runtime = Builder::new_current_thread().enable_all().build()?;
        connection.base_url = connection
            .endpoint(&[
                "api",
                "v1",
                "locations",
                location,
                "targets",
                target,
                "snapshots",
            ])
            .map_err(invalid)?;
        Ok(Self {
            runtime,
            connection,
        })
    }

    #[pyo3(signature=(segments, body=None, upload=None))]
    fn request(
        &self,
        py: Python<'_>,
        segments: Vec<String>,
        body: Option<&str>,
        upload: Option<Vec<u8>>,
    ) -> PyResult<String> {
        let parts: Vec<&str> = segments.iter().map(String::as_str).collect();
        let url = self.connection.endpoint(&parts).map_err(invalid)?;
        let client = &self.connection.client;
        let request = match (body, upload) {
            (None, None) => client.get(url),
            (Some(json), None) => client
                .post(url)
                .json(&serde_json::from_str::<Value>(json).map_err(invalid)?),
            (None, Some(bytes)) => client.put(url).body(bytes),
            _ => return Err(PyValueError::new_err("Expected a single request body")),
        };
        let result: Value = py
            .detach(|| self.runtime.block_on(client_response(request)))
            .map_err(invalid)?;
        Ok(result.to_string())
    }
}

fn invalid(error: impl std::fmt::Display) -> PyErr {
    PyValueError::new_err(error.to_string())
}
