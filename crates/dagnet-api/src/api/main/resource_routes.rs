//! The host authenticates the request and supplies a pool-scoped ResourcePrincipal.

use crate::api::_helpers::resources;
use axum::Router;
use axum::routing::{get, post};
use dagnet_control::resources::main::install_resources::install_resources;
use dagnet_store::store::errors::ControlError;
use dagnet_store::store::models::ControlStore;

pub async fn resource_routes(store: &ControlStore) -> Result<Router, ControlError> {
    install_resources(store).await?;
    Ok(Router::new()
        .route("/api/v1/workers/{id}/protocol", get(resources::protocol))
        .route(
            "/api/v1/workers/{id}/deregister",
            post(resources::deregister),
        )
        .route("/api/resources/demand", get(resources::demand))
        .route("/metrics", get(resources::metrics))
        .route("/api/v1/workers/{id}/heartbeat", post(resources::report))
        .route("/api/v1/workers/{id}/claim", post(resources::claim))
        .route("/api/v1/workers/{id}/finish", post(resources::finish))
        .route("/api/v1/tasks", post(resources::enqueue))
        .route("/api/v1/tasks/{id}", get(resources::status))
        .with_state(store.clone()))
}
