use crate::api::_helpers::transport::publications;
use axum::{
    Router,
    extract::DefaultBodyLimit,
    middleware,
    routing::{get, post},
};
use dagnet_store::store::models::ControlStore;

pub(super) fn scoped_publisher(
    store: &ControlStore,
    key_prefix: &'static str,
) -> Router<ControlStore> {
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
            (store.clone(), key_prefix),
            publications::authorize,
        ))
}
