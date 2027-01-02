//! Run follow, lost-block reads and mutations. Mount only behind person authentication and CSRF protection.
use crate::api::_helpers::transport::asset_run_changes::{cancel_member, cancel_run, retry_member};
use crate::api::_helpers::transport::asset_runs::{
    confirm_stopped, follow_run, run_lost_run_blocks, target_lost_run_blocks,
};
use crate::api::models::DefaultRole;
use crate::api::types::{PersonAction, RunPageHost};
use crate::changes::models::TargetReads;
use crate::lost_runs::models::{LostRunBlock, LostRunBlocks, StaleClaimTimeout};
use axum::{
    Router,
    routing::{get, post},
};
use dagnet_auth::access::types::AmbientGrant;
use dagnet_store::store::models::ControlStore;

pub fn run_page_routes<A: PersonAction, H: RunPageHost>() -> Router<ControlStore>
where
    DefaultRole: AmbientGrant<A>,
{
    Router::new()
        .route(
            "/api/control/locations/{location_id}/targets/{target}/runs/{run_id}/follow",
            get(follow_run::<A, H>),
        )
        .route(
            "/api/control/locations/{location_id}/targets/{target}/runs/{run_id}/lost-run-blocks",
            get(run_lost_run_blocks::<A, H>).layer(axum::Extension(std::sync::Arc::new(
                TargetReads::<(uuid::Uuid, StaleClaimTimeout), LostRunBlocks>::with_shared_writers(
                ),
            ))),
        )
        .route(
            "/api/control/locations/{location_id}/targets/{target}/lost-run-blocks",
            get(target_lost_run_blocks::<A, H>).layer(axum::Extension(std::sync::Arc::new(
                TargetReads::<StaleClaimTimeout, Vec<LostRunBlock>>::with_shared_writers(),
            ))),
        )
        .route(
            "/api/control/runs/{run_id}/confirm-stopped",
            post(confirm_stopped::<H>),
        )
        .route("/api/control/runs/cancel", post(cancel_run::<H>))
        .route("/api/control/runs/retry-member", post(retry_member::<H>))
        .route("/api/control/runs/cancel-member", post(cancel_member::<H>))
}
