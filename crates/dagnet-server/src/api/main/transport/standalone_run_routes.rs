//! `dgn server`'s run routes; mount behind the person sign-in middleware, never on the public exchange router.
use crate::api::_helpers::transport::asset_runs::{
    node_runs, run_change_refused, run_edges, run_family, run_node_changes, run_nodes,
    run_root_failures, runs,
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
        );
    crate::api::constants::STANDALONE_RUN_CHANGES
        .into_iter()
        .fold(reads, |router, path| {
            router.route(path, post(run_change_refused))
        })
}
