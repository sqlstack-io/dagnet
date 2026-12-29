//! The machine half checks location scope and release. A publisher needs a scoped host grant.
use crate::api::_helpers::transport::publications;
use crate::api::models::MachineRelease;
use crate::api::types::PublicationTargets;
use axum::{Router, routing::post};
use dagnet_store::store::models::ControlStore;

pub fn publication_routes(
    store: &ControlStore,
    release: MachineRelease,
    targets: PublicationTargets,
) -> Router<ControlStore> {
    let location = Router::new()
        .route("/work", post(publications::poll))
        .route("/work/{id}", post(publications::answer))
        .route("/{name}/requests/{id}", post(publications::complete));
    super::host_publication_routes::host_publication_routes(
        store,
        (
            release,
            crate::api::constants::STANDALONE_LOGIN_PAGE
                .browser
                .key_prefix,
        ),
        targets,
        location,
    )
    .merge(
        Router::new()
            .route(
                "/api/runs/{run_id}/leases",
                axum::routing::get(crate::api::_helpers::machine::leases::leases),
            )
            .route_layer(axum::middleware::from_fn_with_state(
                (store.clone(), release),
                crate::api::main::machine::_authenticate::authenticate::<
                    crate::health::models::Liveness,
                >,
            )),
    )
}
