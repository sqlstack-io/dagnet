//! The installed server reads a failed node's error code under view.evidence.
use axum::{
    Extension, Json, Router,
    extract::{Path, State},
    routing::get,
};
use dagnet_api::api::errors::ApiError;
use dagnet_auth::credentials::models::{AuditContext, AuthenticatedPerson};
use dagnet_server::{
    access::models::Action,
    api::{main::transport::not_found::not_found, models::DefaultRole},
    evidence::main::sensitive_run_read::sensitive_run_read,
};
use dagnet_store::store::{
    main::query::query,
    models::{ControlStore, Parameter},
};
use serde_json::{Value, json};
use uuid::Uuid;

type Reader = (
    State<ControlStore>,
    (Extension<AuditContext>, Extension<AuthenticatedPerson>),
    Extension<DefaultRole>,
);
pub(super) fn routes() -> Router<ControlStore> {
    Router::new().nest(
        "/api/control/locations/{location_id}/targets/{target}",
        Router::new().route("/runs/{run}/nodes/{node}/error", get(error)),
    )
}

#[derive(serde::Deserialize)]
struct FailedNode {
    location_id: Uuid,
    target: String,
    run: Uuid,
    node: String,
}

async fn error(
    (State(store), (Extension(context), Extension(person)), Extension(role)): Reader,
    Path(FailedNode {
        location_id: location,
        target,
        run,
        node,
    }): Path<FailedNode>,
) -> Result<Json<Value>, ApiError> {
    sensitive_run_read(&store,(&context,person.0),((location,&target,run),role,Action::ViewEvidence),(("node.error",async |tx,_|{
        let (tx,rows)=query(tx,"SELECT node_key,error_code FROM {prefix}run_nodes WHERE run_id=$1 AND node_key=$2 AND status='failed'",vec![Parameter::Id(run),Parameter::Text(node.clone())]).await?;
        Ok((tx,rows.into_iter().next()))
    },|_|json!({"node":node})),None)).await?.flatten().map(|row|Json(json!(row))).ok_or_else(||not_found("failed node not found"))
}
