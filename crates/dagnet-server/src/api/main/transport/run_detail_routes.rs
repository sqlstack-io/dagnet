//! A run's nodes, root failures and node errors, which a host may also serve on a shared run link.
use crate::api::_helpers::transport::asset_runs::{run_node_error, run_nodes, run_root_failures};
use crate::api::models::DefaultRole;
use crate::api::types::{PersonAction, PersonApiHost};
use axum::{Router, routing::get};
use dagnet_auth::access::types::AmbientGrant;
use dagnet_store::store::models::ControlStore;

pub fn run_detail_routes<A: PersonAction, H: PersonApiHost>() -> Router<ControlStore>
where
    DefaultRole: AmbientGrant<A>,
{
    Router::new()
        .route(
            "/api/control/locations/{location_id}/targets/{target}/runs/{run_id}/nodes",
            get(run_nodes::<A, H>),
        )
        .route(
            "/api/control/locations/{location_id}/targets/{target}/runs/{run_id}/root-failures",
            get(run_root_failures::<A, H>),
        )
        .route(
            "/api/control/locations/{location_id}/targets/{target}/runs/{run_id}/nodes/{node_key}/error",
            get(run_node_error::<A, H>),
        )
}
