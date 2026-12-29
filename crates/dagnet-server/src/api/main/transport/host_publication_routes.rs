//! The machine half checks location scope and release. A publisher needs a scoped host grant.
use crate::api::_helpers::transport::publications;
use crate::api::main::machine::_authenticate::authenticate;
use crate::api::models::MachineRelease;
use crate::api::types::PublicationTargets;
use crate::health::models::Liveness;
use axum::{Extension, Router, extract::DefaultBodyLimit, middleware, routing::get};
use dagnet_store::store::models::ControlStore;

pub fn host_publication_routes(
    store: &ControlStore,
    (release, key_prefix): (MachineRelease, &'static str),
    targets: PublicationTargets,
    location: Router<ControlStore>,
) -> Router<ControlStore> {
    let location = location
        .route("/uploads", get(publications::uploads))
        .route("/pending", get(publications::pending))
        .route(
            "/calendars/poll",
            axum::routing::post(publications::calendar_poll),
        )
        .route(
            "/calendars/complete",
            axum::routing::post(publications::calendar_complete),
        )
        .layer(DefaultBodyLimit::max(
            dagnet_api::api::constants::BODY_BYTES,
        ))
        .route_layer(middleware::from_fn_with_state(
            (store.clone(), release),
            authenticate::<Liveness>,
        ));
    let publisher = super::_scoped_publisher::scoped_publisher(store, key_prefix);
    Router::new()
        .nest(
            "/api/v1/locations/{location_id}/targets/{target}/snapshots",
            location.merge(publisher),
        )
        .layer(Extension(targets))
}
