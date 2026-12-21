//! The host supplies target-scoped access and verifies uploaded objects before submission.

use crate::api::_helpers::publications;
use crate::api::types::BundleStorage;
use axum::routing::{get, post};
use axum::{Extension, Router};
use dagnet_control::publication::main::install_publications::install_publications;
use dagnet_store::store::errors::ControlError;
use dagnet_store::store::models::ControlStore;

pub async fn publication_routes(
    store: &ControlStore,
    storage: BundleStorage,
) -> Result<Router, ControlError> {
    install_publications(store).await?;
    Ok(Router::new()
        .route(
            "/{name}/bundles/{digest}/{size}",
            get(publications::probe)
                .put(publications::upload)
                .layer(axum::extract::DefaultBodyLimit::max(128 * 1024 * 1024)),
        )
        .route("/pending", get(publications::pending))
        .route("/{name}/current", get(publications::current))
        .route("/{name}/requests", post(publications::submit))
        .route(
            "/{name}/requests/{id}",
            get(publications::status).post(publications::complete),
        )
        .layer(Extension(storage))
        .with_state(store.clone()))
}
