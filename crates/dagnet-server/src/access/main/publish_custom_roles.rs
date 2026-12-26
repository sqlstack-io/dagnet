//! Each published `roles` document replaces the target's custom roles at once; coverage changes enter the change feed.

use std::collections::{BTreeMap, BTreeSet};

use crate::access::main::record_role_change::record_role_change;
use crate::platform::models::SnapshotRecord;
use dagnet_auth::access::main::decisions::decode_grants::decode_grants;
use dagnet_auth::access::models::RoleGrant;
use dagnet_auth::access::types::AccessAction;
use dagnet_auth::credentials::models::CredentialChange;
use dagnet_store::store::errors::ControlError;
use dagnet_store::store::main::query::query;
use dagnet_store::store::models::{ControlTransaction, Parameter};

/// Replace the target's custom roles with `roles`, recording each role whose grants changed in the change feed.
pub async fn publish_custom_roles<A: AccessAction>(
    mut transaction: ControlTransaction,
    record: &SnapshotRecord,
    roles: BTreeMap<String, Vec<RoleGrant<A>>>,
) -> Result<ControlTransaction, ControlError> {
    let scope = vec![
        Parameter::Id(record.location_id),
        Parameter::Text(record.target.clone()),
    ];
    let rows;
    (transaction, rows) = query(
        transaction,
        "SELECT role_key,resolved_grants_json FROM {prefix}effective_roles WHERE location_id=$1 AND target=$2",
        scope.clone(),
    )
    .await?;
    let mut previous: BTreeMap<String, Vec<RoleGrant<A>>> = BTreeMap::new();
    for row in &rows {
        previous.insert(
            row["role_key"].as_str().unwrap_or_default().into(),
            decode_grants(&row["resolved_grants_json"])?,
        );
    }
    let keys: BTreeSet<&String> = previous.keys().chain(roles.keys()).collect();
    for key in keys {
        let (before, after) = (previous.get(key), roles.get(key));
        if before != after {
            transaction = record_role_change(
                transaction,
                (record.snapshot_id, key),
                (before.map(Vec::as_slice), after.map(Vec::as_slice)),
            )
            .await?;
        }
    }
    (transaction, _) = query(
        transaction,
        "DELETE FROM {prefix}effective_roles WHERE location_id=$1 AND target=$2",
        scope,
    )
    .await?;
    for (key, grants) in roles {
        let grants = serde_json::to_string(&grants)
            .map_err(|error| ControlError::Invalid(error.to_string()))?;
        (transaction, _) = query(
            transaction,
            "INSERT INTO {prefix}effective_roles (location_id,target,role_key,resolved_grants_json) VALUES ($1,$2,$3,$4)",
            vec![
                Parameter::Id(record.location_id),
                Parameter::Text(record.target.clone()),
                Parameter::Text(key),
                Parameter::Text(grants),
            ],
        )
        .await?;
    }
    transaction.changes.insert(CredentialChange::Credentials);
    Ok(transaction)
}
