//! Whether a person may view every node of a target, unaudited: a change feed rechecks it before every notice.

use uuid::Uuid;

use crate::access::_helpers::snapshot_node_keys::snapshot_node_keys;
use crate::access::models::Action;
use crate::api::models::DefaultRole;
use dagnet_auth::access::main::decisions::decide_grant::decide_grant;
use dagnet_auth::access::main::decisions::person_role_rows::person_role_rows;
use dagnet_auth::access::models::{GrantDecision, PermissionScope};
use dagnet_store::store::errors::ControlError;
use dagnet_store::store::main::begin::begin;
use dagnet_store::store::main::commit::commit;
use dagnet_store::store::main::query::query;
use dagnet_store::store::models::{ControlStore, Parameter, TransactionMode};

/// False for a disabled or unknown person and for a target with no current publication at a location that isn't archived.
pub async fn person_holds_view(
    store: &ControlStore,
    principal_id: Uuid,
    (location_id, target): (Uuid, &str),
    default_role: DefaultRole,
) -> Result<bool, ControlError> {
    let transaction = begin(store, TransactionMode::Read).await?;
    let (transaction, current) = query(
        transaction,
        "SELECT c.snapshot_id FROM {prefix}current_snapshots c JOIN {prefix}locations l \
         ON l.location_id=c.location_id WHERE l.archived_at IS NULL AND c.location_id=$1 AND c.target=$2",
        vec![Parameter::Id(location_id), Parameter::Text(target.into())],
    )
    .await?;
    let Some(current) = current.first() else {
        commit(transaction).await?;
        return Ok(false);
    };
    let snapshot_id: Uuid = serde_json::from_value(current["snapshot_id"].clone())
        .map_err(|error| ControlError::Invalid(error.to_string()))?;
    let (transaction, nodes) = snapshot_node_keys(transaction, snapshot_id).await?;
    let (transaction, rows) =
        person_role_rows(transaction, principal_id, Some(target.into())).await?;
    commit(transaction).await?;
    let Some(rows) = rows else {
        return Ok(false);
    };
    let scope = PermissionScope {
        action: Action::View,
        location_id: Some(location_id),
        target: Some(target.into()),
        nodes,
    };
    Ok(matches!(
        decide_grant(&rows, &scope, default_role),
        GrantDecision::Granted(_)
    ))
}
