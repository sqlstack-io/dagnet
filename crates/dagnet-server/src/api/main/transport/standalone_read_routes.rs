//! `dgn server`'s reads of its published jobs, triggers and snapshots; mount behind the person sign-in middleware.
use crate::api::_helpers::transport::asset_reads::{
    job, jobs, providers, roles, sensor_events, sensor_state, snapshots, triggers,
};
use axum::{Router, routing::get};
use dagnet_store::store::models::ControlStore;

pub fn standalone_read_routes() -> Router<ControlStore> {
    Router::new()
        .route(
            "/api/control/locations/{location_id}/targets/{target}/jobs",
            get(jobs),
        )
        .route(
            "/api/control/locations/{location_id}/targets/{target}/providers",
            get(providers),
        )
        .route(
            "/api/control/locations/{location_id}/targets/{target}/snapshots",
            get(snapshots),
        )
        .route(
            "/api/control/locations/{location_id}/targets/{target}/triggers",
            get(triggers),
        )
        .route(
            "/api/control/locations/{location_id}/targets/{target}/triggers/{trigger_id}/sensor",
            get(sensor_state),
        )
        .route(
            "/api/control/locations/{location_id}/targets/{target}/jobs/{job_key}",
            get(job),
        )
        .route(
            "/api/control/locations/{location_id}/targets/{target}/sensors/{name}/events",
            get(sensor_events),
        )
        .route(
            "/api/admin/locations/{location_id}/targets/{target}/roles",
            get(roles),
        )
}
