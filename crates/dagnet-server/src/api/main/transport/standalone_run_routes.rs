//! `dgn server`'s run routes; mount behind the person sign-in middleware, never on the public exchange router.
use crate::api::_helpers::transport::asset_run_changes::{
    cancel_member, cancel_run, rerun, retry_member,
};
use crate::api::_helpers::transport::asset_runs::{
    confirm_stopped, follow_run, plan_job, request_job, run_change_refused, run_family,
    run_lost_run_blocks, run_node_changes, runs, target_lost_run_blocks,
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
            "/api/control/locations/{location_id}/targets/{target}/runs/{run_id}/node-changes",
            get(run_node_changes),
        )
        .route(
            "/api/control/locations/{location_id}/targets/{target}/runs/{run_id}/family",
            get(run_family),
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
