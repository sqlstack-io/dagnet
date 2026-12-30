use crate::api::_helpers::machine::trigger_reads;
use crate::api::main::machine::_authenticate::authenticate;
use crate::api::models::MachineRelease;
use crate::api::types::RunProcessTokenRead;
use axum::{Router, routing::get};
use axum::{extract::DefaultBodyLimit, middleware};
use dagnet_api::api::constants::BODY_BYTES;
use dagnet_store::store::models::ControlStore;

/// Apply the same body limit, bearer and release checks to shared and host endpoints.
pub fn machine_routes<
    P: crate::run_output::types::OutputProgress + 'static,
    W: RunProcessTokenRead,
    C: crate::api::types::ChangeWatch,
    R: crate::platform::types::WorkRecord + Sync + 'static,
>(
    store: &ControlStore,
    host: MachineRelease,
    routes: Router<ControlStore>,
) -> Router<ControlStore> {
    routes
        .route(
            "/api/runs/{run_id}/leases",
            get(crate::api::_helpers::machine::leases::leases),
        )
        .route(
            "/api/runs/{run_id}/output/batches",
            axum::routing::post(crate::api::_helpers::machine::output::output_batch::<P>),
        )
        .route(
            "/api/locations/{location_id}/work/{request_id}/progress",
            axum::routing::post(crate::api::_helpers::machine::work::progress::<R>),
        )
        .route(
            "/api/locations/{location_id}/targets/{target}/changes",
            get(crate::api::_helpers::transport::changes::subscribe::<C>),
        )
        .route(
            "/api/locations/{location_id}/targets/{target}/triggers/{trigger_id}/events",
            get(trigger_reads::events),
        )
        .route(
            "/api/locations/{location_id}/targets/{target}/triggers/{trigger_id}/ticks",
            get(trigger_reads::ticks),
        )
        .layer(DefaultBodyLimit::max(BODY_BYTES))
        .route_layer(middleware::from_fn_with_state(
            (store.clone(), host),
            authenticate::<W>,
        ))
}
