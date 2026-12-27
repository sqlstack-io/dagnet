//! `dgn server`'s reads of its published jobs, triggers and snapshots; mount behind the person sign-in middleware.
use crate::api::_helpers::transport::asset_health::{health, problems};
use crate::api::_helpers::transport::asset_reads::{
    discovered, job, jobs, node_code, roles, sensor_events, snapshots, triggers,
};
use crate::api::_helpers::transport::asset_selection::{
    evaluate, past_runs, variables, vocabulary,
};
use crate::api::main::transport::person_read_routes::person_read_routes;
use axum::{Router, routing::get};
use dagnet_store::store::models::ControlStore;

pub fn standalone_read_routes() -> Router<ControlStore> {
    Router::new()
        .route(
            "/api/control/locations/{location_id}/targets/{target}/jobs",
            get(jobs),
        )
        .route(
            "/api/control/locations/{location_id}/targets/{target}/nodes/{node_key}/code",
            get(node_code),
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
        .route(
            "/api/control/locations/{location_id}/targets/{target}/discovered",
            get(discovered),
        )
        .route("/api/control/platform/problems", get(problems))
        .route(
            "/api/control/locations/{location_id}/targets/{target}/health",
            get(health),
        )
        .route(
            "/api/control/locations/{location_id}/targets/{target}/selection",
            get(evaluate),
        )
        .route(
            "/api/control/locations/{location_id}/targets/{target}/selection/vocabulary",
            get(vocabulary),
        )
        .route(
            "/api/control/locations/{location_id}/targets/{target}/selection/variables",
            get(variables),
        )
        .route(
            "/api/control/locations/{location_id}/targets/{target}/selection/runs",
            get(past_runs),
        )
        .merge(person_read_routes::<
            crate::access::models::Action,
            crate::scheduler::models::AssetRunHost,
        >())
        .merge(
            crate::api::main::transport::republish_routes::republish_routes::<
                crate::scheduler::models::AssetRunHost,
            >(),
        )
}
