//! Discovered sets for a signed-in person or an explicitly anonymous republisher.
use crate::api::_helpers::transport::asset_reads::discovered;
use crate::api::models::DefaultRole;
use crate::api::types::PersonAction;
use axum::{Router, routing::get};
use dagnet_auth::access::types::AmbientGrant;
use dagnet_store::store::models::ControlStore;

pub fn discovered_route<A: PersonAction>() -> Router<ControlStore>
where
    DefaultRole: AmbientGrant<A>,
{
    Router::new().route(
        "/api/control/locations/{location_id}/targets/{target}/discovered",
        get(discovered::<A>),
    )
}
