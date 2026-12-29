//! `dgn server`'s run routes; mount behind the person sign-in middleware, never on the public exchange router.
use crate::access::models::Action;
use crate::api::_helpers::transport::asset_run_changes::{confirm_retry, plan_retry, rerun};
use crate::api::_helpers::transport::asset_runs::{
    plan_job, request_job, run_change_refused, worker_capacity,
};
use crate::api::main::transport::run_page_routes::run_page_routes;
use crate::scheduler::models::AssetRunHost;
use axum::{
    Router,
    routing::{get, post},
};
use dagnet_store::store::models::ControlStore;

pub fn standalone_run_routes() -> Router<ControlStore> {
    let reads = run_page_routes::<Action, AssetRunHost>()
        .route(
            "/api/locations/{location_id}/targets/{target}/capacity",
            get(worker_capacity),
        )
        .route("/api/control/runs/retry-member/plan", post(plan_retry))
        .route(
            "/api/control/runs/retry-member/confirm",
            post(confirm_retry),
        )
        .route("/api/control/runs/rerun", post(rerun))
        .route("/api/control/runs", post(request_job))
        .route("/api/control/runs/plan", post(plan_job));
    crate::api::constants::STANDALONE_RUN_CHANGES
        .into_iter()
        .fold(reads, |router, path| {
            router.route(path, post(run_change_refused))
        })
}
