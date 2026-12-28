//! A missing run must not disclose its absence to someone who cannot rerun it.
use crate::api::models::DefaultRole;
use dagnet_auth::access::main::decisions::authorize_person::authorize_person;
use dagnet_auth::access::models::PermissionScope;
use dagnet_auth::access::types::{AccessAction, AmbientGrant};
use dagnet_auth::credentials::models::AuditContext;
use dagnet_store::store::errors::ControlError;
use dagnet_store::store::main::query::query;
use dagnet_store::store::models::{ControlTransaction, Parameter};
use dagnet_store::store::types::Row;
use uuid::Uuid;

/// Each host decodes the request and status in its own error order, then checks the selected nodes.
pub async fn rerun_source<A: AccessAction + Send + Sync>(
    transaction: ControlTransaction,
    (context, credentials): (&AuditContext, Option<Uuid>),
    run_id: Uuid,
    action: A,
) -> Result<(ControlTransaction, Row), ControlError>
where
    DefaultRole: AmbientGrant<A>,
{
    let (transaction, mut rows) = query(
        transaction,
        "SELECT request_json, status FROM {prefix}runs WHERE run_id=$1",
        vec![Parameter::Id(run_id)],
    )
    .await?;
    if let Some(row) = rows.pop() {
        return Ok((transaction, row));
    }
    if let Some(credentials) = credentials {
        authorize_person(
            transaction,
            (context, credentials),
            &PermissionScope::action(action, None),
            DefaultRole::None,
        )
        .await?;
    }
    Err(ControlError::Invalid("source run was not found".into()))
}
