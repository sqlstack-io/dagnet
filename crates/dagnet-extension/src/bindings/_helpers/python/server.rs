//! Host scoped routes on the control store. Project code runs only at the location.

use axum::Router;
use axum::extract::Request;
use axum::http::header::AUTHORIZATION;
use axum::middleware::{Next, from_fn};
use dagnet_api::api::main::{
    publication_routes::publication_routes, resource_routes::resource_routes,
};
use dagnet_api::api::models::{PublicationAccess, PublicationRole, ResourcePrincipal};
use dagnet_api::api::types::BundleStorage;
use dagnet_control::publication::models::Target;
use dagnet_control::resources::constants::LOCAL_HOST;
use dagnet_store::store::errors::ControlError;
use dagnet_store::store::main::open_store_with::open_store_with;
use pyo3::exceptions::PyValueError;
use pyo3::prelude::{Py, PyAny, PyResult, Python, pyfunction};
use pyo3::types::PyBytes;
use std::collections::BTreeMap;
use std::sync::Arc;
use tokio::net::TcpListener;
use tokio::runtime::Builder;

#[pyfunction]
pub(crate) fn serve(
    py: Python<'_>,
    endpoint: (String, String, Py<PyAny>),
    resources: &str,
    targets: Vec<(String, String, Py<PyAny>)>,
) -> PyResult<()> {
    let (address, database, ready) = endpoint;
    let workers: BTreeMap<String, ResourcePrincipal> =
        serde_json::from_str(resources).map_err(invalid)?;
    let runtime = Builder::new_multi_thread().enable_all().build()?;
    py.detach(move || {
        runtime.block_on(async move {
            let store = open_store_with(&database, LOCAL_HOST)
                .await
                .map_err(invalid)?;
            let mut router = resource_routes(&store)
                .await
                .map_err(invalid)?
                .layer(from_fn(move |mut request: Request, next: Next| {
                    if let Some(identity) = credential(&request)
                        .and_then(|key| workers.get(key))
                        .cloned()
                    {
                        request.extensions_mut().insert(identity);
                    }
                    async move { next.run(request).await }
                }));
            for (settings, credentials, storage) in targets {
                let target: Target = serde_json::from_str(&settings).map_err(invalid)?;
                let grants: BTreeMap<String, PublicationRole> =
                    serde_json::from_str(&credentials).map_err(invalid)?;
                let prefix = format!(
                    "/api/v1/locations/{}/targets/{}/snapshots",
                    target.location_id, target.target
                );
                let routes = publication_routes(&store, objects(storage))
                    .await
                    .map_err(invalid)?;
                router = router.nest(&prefix, authorized(routes, target, grants));
            }
            let listener = TcpListener::bind(address).await?;
            let bound = listener.local_addr()?.to_string();
            Python::attach(|py| ready.call1(py, (bound,)))?;
            axum::serve(listener, router).await?;
            Ok(())
        })
    })
}

fn authorized(routes: Router, target: Target, grants: BTreeMap<String, PublicationRole>) -> Router {
    routes.layer(from_fn(move |mut request: Request, next: Next| {
        if let Some(role) = credential(&request)
            .and_then(|key| grants.get(key))
            .cloned()
        {
            request.extensions_mut().insert(PublicationAccess {
                target: target.clone(),
                role,
            });
        }
        async move { next.run(request).await }
    }))
}

fn credential(request: &Request) -> Option<&str> {
    let header = request.headers().get(AUTHORIZATION)?;
    let Ok(text) = header.to_str() else {
        return None;
    };
    text.strip_prefix("Bearer ")
        .filter(|value| !value.is_empty())
}

fn objects(storage: Py<PyAny>) -> BundleStorage {
    Arc::new(move |digest, size, body| {
        tokio::task::block_in_place(|| {
            Python::attach(|py| {
                let payload = body.map(|bytes| PyBytes::new(py, &bytes));
                storage
                    .call1(py, ((digest, size, payload),))
                    .and_then(|value| value.extract(py))
                    .map_err(|_| {
                        ControlError::Invalid("Bundle storage or verification failed".into()).into()
                    })
            })
        })
    })
}

fn invalid(error: impl std::fmt::Display) -> pyo3::PyErr {
    PyValueError::new_err(error.to_string())
}
