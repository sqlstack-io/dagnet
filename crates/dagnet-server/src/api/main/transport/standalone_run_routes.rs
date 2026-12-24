//! `dgn server`'s run routes; mount behind the person sign-in middleware, never on the public exchange router.
use crate::api::_helpers::transport::asset_runs::{
    confirm_stopped, follow_run, node_runs, plan_job, request_job, run_change_refused, run_edges,
    run_events, run_family, run_lost_run_blocks, run_node_changes, run_node_error, run_node_errors,
    run_nodes, run_output, run_root_failures, runs, target_lost_run_blocks,
};
use crate::api::_helpers::transport::asset_run_changes::{
    cancel_member, cancel_run, rerun, retry_member,
};
use axum::{
    Router,
    routing::{get, post},
};
use dagnet_store::store::models::ControlStore;

pub fn standalone_run_routes() -> Router<ControlStore> {
    let reads = Router::new()
        .route(
            "/api/control/locations/{location_id}/targets/{target}/runs",
            get(runs),
        )
        .route(
            "/api/control/locations/{location_id}/targets/{target}/runs/{run_id}/nodes",
            get(run_nodes),
        )
        .route(
            "/api/control/locations/{location_id}/targets/{target}/runs/{run_id}/node-changes",
            get(run_node_changes),
        )
        .route(
            "/api/control/locations/{location_id}/targets/{target}/runs/{run_id}/family",
            get(run_family),
        )
        .route(
            "/api/control/locations/{location_id}/targets/{target}/runs/{run_id}/root-failures",
            get(run_root_failures),
        )
        .route(
            "/api/control/locations/{location_id}/targets/{target}/runs/{run_id}/edges",
            get(run_edges),
        )
        .route(
            "/api/control/locations/{location_id}/targets/{target}/nodes/{node_key}/runs",
            get(node_runs),
        )
        .route(
            "/api/control/locations/{location_id}/targets/{target}/runs/{run_id}/events",
            get(run_events),
        )
        .route(
            "/api/control/locations/{location_id}/targets/{target}/runs/{run_id}/output",
            get(run_output),
        )
        .route(
            "/api/control/locations/{location_id}/targets/{target}/runs/{run_id}/nodes/{node_key}/error",
            get(run_node_error),
        )
        .route(
            "/api/control/locations/{location_id}/targets/{target}/node-errors",
            post(run_node_errors),
        )
        .route(
            "/api/control/locations/{location_id}/targets/{target}/runs/{run_id}/follow",
            get(follow_run),
        )
        .route(
            "/api/control/locations/{location_id}/targets/{target}/runs/{run_id}/lost-run-blocks",
            get(run_lost_run_blocks),
        )
        .route(
            "/api/control/locations/{location_id}/targets/{target}/lost-run-blocks",
            get(target_lost_run_blocks),
        )
        .route(
            "/api/control/runs/{run_id}/confirm-stopped",
            post(confirm_stopped),
        )
        .route("/api/control/runs/cancel", post(cancel_run))
        .route("/api/control/runs/rerun", post(rerun))
        .route("/api/control/runs/retry-member", post(retry_member))
        .route("/api/control/runs/cancel-member", post(cancel_member))
        .route("/api/control/runs", post(request_job))
        .route("/api/control/runs/plan", post(plan_job));
    crate::api::constants::STANDALONE_RUN_CHANGES
        .into_iter()
        .fold(reads, |router, path| {
            router.route(path, post(run_change_refused))
        })
}
