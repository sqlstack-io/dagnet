use crate::api::_helpers::transport::publications;
use axum::{
    Router,
    extract::DefaultBodyLimit,
    middleware,
    routing::{get, post},
};
use dagnet_store::store::models::ControlStore;

/// Mount directly for scoped keys and behind the person guard for signed-in CLI sessions.
pub fn publisher_routes(store: &ControlStore) -> Router<ControlStore> {
    Router::new()
        .route(
            "/{name}/bundles/{digest}/{size}",
            get(publications::bundle)
                .put(publications::bundle)
                .layer(DefaultBodyLimit::max(128 * 1024 * 1024)),
        )
        .route("/{name}/requests", post(publications::submit))
        .route("/{name}/requests/{id}", get(publications::status))
        .route_layer(middleware::from_fn_with_state(
            store.clone(),
            publications::authorize,
        ))
}
