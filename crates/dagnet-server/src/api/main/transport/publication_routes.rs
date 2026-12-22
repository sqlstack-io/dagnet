//! The machine half checks location scope and release. A publisher needs a scoped host grant.
use crate::api::_helpers::transport::publications;
use crate::api::main::machine::_authenticate::authenticate;
use crate::api::models::MachineRelease;
use crate::api::types::PublicationTargets;
use crate::health::models::Liveness;
use axum::{
    Extension, Router,
    extract::DefaultBodyLimit,
    middleware,
    routing::{get, post},
};
use dagnet_store::store::models::ControlStore;

pub fn publication_routes(
    store: &ControlStore,
    release: MachineRelease,
    targets: PublicationTargets,
) -> Router<ControlStore> {
    let location = Router::new()
        .route("/pending", get(publications::pending))
        .route("/work", post(publications::poll))
        .route("/work/{id}", post(publications::answer))
        .route("/{name}/requests/{id}", post(publications::complete))
        .layer(DefaultBodyLimit::max(
            dagnet_api::api::constants::BODY_BYTES,
        ))
        .route_layer(middleware::from_fn_with_state(
            (store.clone(), release),
            authenticate::<Liveness>,
        ));
    let publisher = Router::new()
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
        ));
    Router::new()
        .nest(
            "/api/v1/locations/{location_id}/targets/{target}/snapshots",
            location.merge(publisher),
        )
        .layer(Extension(targets))
}
