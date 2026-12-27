//! Run listings and families, also available on hosts that explicitly enable shared run links.
use crate::api::_helpers::transport::asset_runs::{run_family, runs};
use crate::api::models::DefaultRole;
use crate::api::types::PersonAction;
use crate::runs::types::RunReadHost;
use axum::{Router, routing::get};
use dagnet_auth::access::types::AmbientGrant;
use dagnet_store::store::models::ControlStore;

pub fn run_listing_routes<A: PersonAction, H: RunReadHost>() -> Router<ControlStore>
where
    DefaultRole: AmbientGrant<A>,
    H::Record: serde::Serialize,
{
    Router::new()
        .route(
            "/api/control/locations/{location_id}/targets/{target}/runs",
            get(runs::<A, H>),
        )
        .route(
            "/api/control/locations/{location_id}/targets/{target}/runs/{run_id}/family",
            get(run_family::<A, H>),
        )
}
