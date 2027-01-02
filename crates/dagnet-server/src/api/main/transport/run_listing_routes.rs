//! Run listings and families, also available on hosts that explicitly enable shared run links.
use crate::api::_helpers::transport::asset_runs::{run_family, runs};
use crate::api::_helpers::transport::run_rows::run_rows;
use crate::api::models::DefaultRole;
use crate::api::types::PersonAction;
use crate::changes::models::TargetReads;
use crate::runs::models::{RunPage, RunRowQuery};
use crate::runs::types::RunReadHost;
use crate::runs::types::RunsListing;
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
            "/api/control/locations/{location_id}/targets/{target}/runs/page",
            get(run_rows::<A, H>).layer(axum::Extension(std::sync::Arc::new(TargetReads::<
                RunRowQuery,
                RunPage<H::Record>,
            >::new(
                &[]
            )))),
        )
        .route(
            "/api/control/locations/{location_id}/targets/{target}/runs",
            get(runs::<A, H>).layer(axum::Extension(std::sync::Arc::new(TargetReads::<
                RunsListing,
                crate::runs::types::HeldHistory<H::Record>,
            >::with_shared_writers(
            )))),
        )
        .route(
            "/api/control/locations/{location_id}/targets/{target}/runs/{run_id}/family",
            get(run_family::<A, H>),
        )
}
