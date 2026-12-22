use crate::api::_helpers::browser::approvals::decide;
use axum::{Extension, Router, routing::post};
use dagnet_auth::access::types::AccessAction;
use dagnet_store::store::models::ControlStore;

pub fn publication_approval_routes<A: AccessAction + Send + Sync>(
    action: A,
) -> Router<ControlStore> {
    Router::new()
        .route("/api/auth/cli/publication/decision", post(decide::<A>))
        .layer(Extension(action))
}
