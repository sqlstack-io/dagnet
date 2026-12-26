//! A custom role's coverage change, in its snapshot's change feed.

use serde::Serialize;
use uuid::Uuid;

use crate::access::_helpers::custom_roles::grants_digest;
use crate::access::types::GrantChange;
use dagnet_store::store::errors::ControlError;
use dagnet_store::store::main::query::query;
use dagnet_store::store::models::{ControlTransaction, Parameter};

/// Append a role's coverage change to the snapshot's change feed, after its node changes.
pub async fn record_role_change<A: Serialize>(
    transaction: ControlTransaction,
    (snapshot_id, role_key): (Uuid, &str),
    (before, after): GrantChange<'_, A>,
) -> Result<ControlTransaction, ControlError> {
    let kind = match (before, after) {
        (None, _) => "added",
        (Some(_), Some(_)) => "changed",
        (Some(_), None) => "removed",
    };
    let (transaction, rows) = query(
        transaction,
        "SELECT COALESCE(MAX(change_seq) + 1, 0) AS next FROM {prefix}snapshot_changes WHERE snapshot_id=$1",
        vec![Parameter::Id(snapshot_id)],
    )
    .await?;
    let sequence = rows
        .first()
        .and_then(|row| row["next"].as_i64())
        .unwrap_or_default();
    let (transaction, _) = query(transaction,
        "INSERT INTO {prefix}snapshot_changes (snapshot_id, change_seq, change_kind, subject_key, before_hash, after_hash) \
         VALUES ($1,$2,$3,$4,$5,$6)",
        vec![Parameter::Id(snapshot_id), Parameter::Integer(sequence), Parameter::Text(kind.into()),
            Parameter::Text(format!("role:{role_key}")), Parameter::OptionalText(grants_digest(before)?),
            Parameter::OptionalText(grants_digest(after)?)]).await?;
    Ok(transaction)
}
