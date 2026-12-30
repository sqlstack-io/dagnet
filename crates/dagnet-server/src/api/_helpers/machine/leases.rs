//! A run process may read only its current run's live leases.

use axum::{
    Extension, Json,
    extract::{Path, State},
};
use dagnet_api::api::errors::ApiError;
use dagnet_auth::credentials::models::TokenIdentity;
use dagnet_control::inventory::models::Lease;
use dagnet_store::store::{
    main::{begin::begin, commit::commit, query::query, query_records::query_records},
    models::{ControlStore, Parameter, TransactionMode},
};
use uuid::Uuid;

use crate::api::main::machine::require_run_process::require_run_process;

#[utoipa::path(get, path = "/api/runs/{run_id}/leases", params(("run_id" = Uuid, Path)),
    responses((status = 200, body = [Lease]), (status = 401, description = "Invalid credential"),
        (status = 403, description = "Run not authorized")), security(("bearer" = [])))]
pub(crate) async fn leases(
    State(store): State<ControlStore>,
    Extension(identity): Extension<TokenIdentity>,
    Path(run_id): Path<Uuid>,
) -> Result<Json<Vec<Lease>>, ApiError> {
    let claim = require_run_process(&identity, run_id)?;
    let tx = begin(&store, TransactionMode::Read).await?;
    let (tx, active) = query(
        tx,
        "SELECT 1 FROM {prefix}runs WHERE run_id=$1 AND worker_instance=$2 \
         AND status IN ('launched','running') AND cancel_requested_at IS NULL",
        vec![Parameter::Id(run_id), Parameter::Id(claim)],
    )
    .await?;
    if active.is_empty() {
        return Err(ApiError {
            status: axum::http::StatusCode::FORBIDDEN,
            message: "credential does not authorize this run".into(),
            decision_id: None,
            code: None,
            field: None,
            cause: None,
        });
    }
    let now = tx.now;
    let (tx, leases) = query_records(tx,
        "SELECT l.lease_id,l.node_key,l.attempt,l.unit_id,l.amount_microunits,l.memory_bytes,l.expires_at \
         FROM {prefix}node_resource_leases l JOIN {prefix}sandbox_worker_sessions s USING(session_id) \
         WHERE l.run_id=$1 AND l.expires_at>$2 AND s.expires_at>$2 ORDER BY l.node_key,l.unit_id",
        vec![Parameter::Id(run_id), Parameter::Time(now)]).await?;
    commit(tx).await?;
    Ok(Json(leases))
}
