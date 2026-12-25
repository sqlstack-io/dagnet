//! `dgn server`'s reads of its published jobs, triggers and snapshots; mount behind the person sign-in middleware.
use crate::api::_helpers::transport::asset_checks::{
    check_evidence, check_history, checks, run_check_evidence,
};
use crate::api::_helpers::transport::asset_health::{health, problems};
use crate::api::_helpers::transport::asset_reads::{
    discovered, job, jobs, node_code, node_states, nodes, providers, roles, sensor_events,
    sensor_state, snapshots, triggers,
};
use crate::api::_helpers::transport::asset_selection::{
    evaluate, past_runs, variables, vocabulary,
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
        .route(
            "/api/control/locations/{location_id}/targets/{target}/discovered",
            get(discovered),
        )
        .route(
            "/api/control/locations/{location_id}/targets/{target}/nodes",
            get(nodes),
        )
        .route(
            "/api/control/locations/{location_id}/targets/{target}/node-states",
            get(node_states),
        )
        .route(
            "/api/control/locations/{location_id}/targets/{target}/checks",
            get(checks),
        )
        .route(
            "/api/control/locations/{location_id}/targets/{target}/checks/{binding_key}",
            get(check_history),
        )
        .route(
            "/api/control/locations/{location_id}/targets/{target}/checks/{binding_key}/results/{event_id}/evidence",
            get(check_evidence),
        )
        .route(
            "/api/control/locations/{location_id}/targets/{target}/runs/{run_id}/checks/{result_id}/evidence",
            get(run_check_evidence),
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
        .merge(
            crate::api::main::transport::republish_routes::republish_routes::<
                crate::scheduler::models::AssetRunHost,
            >(),
        )
}
