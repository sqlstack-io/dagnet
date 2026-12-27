//! A signed-in person's reads of a host's runs, checks, nodes, providers and sensors; mount behind the person sign-in middleware. It already includes `run_detail_routes`, so mount that alone only on another router, such as one for shared run links.
use crate::api::_helpers::transport::asset_checks::{
    check_evidence, check_history, checks, run_check_evidence,
};
use crate::api::_helpers::transport::asset_reads::{
    node_states, nodes, providers, sensor_state, snapshot_document,
};
use crate::api::_helpers::transport::asset_runs::{
    node_runs, run_edges, run_events, run_node_errors, run_output,
};
use crate::api::main::transport::run_detail_routes::run_detail_routes;
use crate::api::models::DefaultRole;
use crate::api::types::{PersonAction, PersonApiHost};
use axum::{
    Router,
    routing::{get, post},
};
use dagnet_auth::access::types::AmbientGrant;
use dagnet_store::store::models::ControlStore;

pub fn person_read_routes<A: PersonAction, H: PersonApiHost>() -> Router<ControlStore>
where
    DefaultRole: AmbientGrant<A>,
{
    Router::new()
        .route(
            "/api/control/locations/{location_id}/targets/{target}/runs/{run_id}/edges",
            get(run_edges::<A, H>),
        )
        .route(
            "/api/control/locations/{location_id}/targets/{target}/nodes/{node_key}/runs",
            get(node_runs::<A, H>),
        )
        .route(
            "/api/control/locations/{location_id}/targets/{target}/runs/{run_id}/events",
            get(run_events::<A, H>),
        )
        .route(
            "/api/control/locations/{location_id}/targets/{target}/runs/{run_id}/output",
            get(run_output::<A, H>),
        )
        .route(
            "/api/control/locations/{location_id}/targets/{target}/node-errors",
            post(run_node_errors::<A, H>),
        )
        .route(
            "/api/control/locations/{location_id}/targets/{target}/providers",
            get(providers::<A, H>),
        )
        .route(
            "/api/control/locations/{location_id}/targets/{target}/triggers/{trigger_id}/sensor",
            get(sensor_state::<A, H>),
        )
        .route(
            "/api/control/locations/{location_id}/targets/{target}/nodes",
            get(nodes::<A, H>),
        )
        .route(
            "/api/control/locations/{location_id}/targets/{target}/node-states",
            get(node_states::<A, H>),
        )
        .route(
            "/api/control/locations/{location_id}/targets/{target}/snapshot-documents/{kind}",
            get(snapshot_document::<A, H>),
        )
        .route(
            "/api/control/locations/{location_id}/targets/{target}/checks",
            get(checks::<A, H>),
        )
        .route(
            "/api/control/locations/{location_id}/targets/{target}/checks/{binding_key}",
            get(check_history::<A, H>),
        )
        .route(
            "/api/control/locations/{location_id}/targets/{target}/checks/{binding_key}/results/{event_id}/evidence",
            get(check_evidence::<H>),
        )
        .route(
            "/api/control/locations/{location_id}/targets/{target}/runs/{run_id}/checks/{result_id}/evidence",
            get(run_check_evidence::<H>),
        )
        .merge(run_detail_routes::<A, H>())
}
