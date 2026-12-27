//! Report what a person may do without auditing; only display uses this, never a request's authorization.

use std::collections::BTreeSet;

use uuid::Uuid;

use crate::access::models::{PersonGrants, TargetGrants};
use crate::api::models::DefaultRole;
use crate::snapshots::main::read_snapshot_keys::read_snapshot_keys;
use dagnet_auth::access::main::decisions::allowed::allowed;
use dagnet_auth::access::main::decisions::person_role_rows::person_role_rows;
use dagnet_auth::access::types::{AccessAction, AmbientGrant};
use dagnet_store::store::errors::ControlError;
use dagnet_store::store::main::query::query;
use dagnet_store::store::models::{ControlTransaction, Parameter};

/// `None` for a disabled or unknown person; targets without view on any node are left out.
pub async fn read_person_access_in<A: AccessAction>(
    transaction: ControlTransaction,
    principal_id: Uuid,
    default_role: DefaultRole,
) -> Result<(ControlTransaction, Option<PersonGrants<A>>), ControlError>
where
    DefaultRole: AmbientGrant<A>,
{
    let (transaction, people) = query(
        transaction,
        "SELECT name FROM {prefix}principals WHERE principal_id=$1 AND disabled_at IS NULL",
        vec![Parameter::Id(principal_id)],
    )
    .await?;
    let Some(name) = people
        .first()
        .map(|row| row["name"].as_str().unwrap_or_default().to_owned())
    else {
        return Ok((transaction, None));
    };
    let (transaction, rows) = person_role_rows(transaction, principal_id, None).await?;
    let actions: Vec<A> = allowed(
        &rows.unwrap_or_default(),
        (None, None),
        &BTreeSet::new(),
        DefaultRole::None,
    );
    let (mut transaction, targets) = query(
        transaction,
        "SELECT l.location_id,l.name,c.target,c.snapshot_id FROM {prefix}current_snapshots c \
         JOIN {prefix}locations l ON l.location_id=c.location_id WHERE l.archived_at IS NULL \
         ORDER BY l.name,c.target",
        Vec::new(),
    )
    .await?;
    let mut locations: Vec<TargetGrants<A>> = Vec::new();
    for current in targets {
        let location_id: Uuid = serde_json::from_value(current["location_id"].clone())
            .map_err(|error| ControlError::Invalid(error.to_string()))?;
        let target = current["target"].as_str().unwrap_or_default().to_owned();
        let snapshot_id: Uuid = serde_json::from_value(current["snapshot_id"].clone())
            .map_err(|error| ControlError::Invalid(error.to_string()))?;
        let (next, nodes) = read_snapshot_keys(transaction, snapshot_id).await?;
        let (next, rows) = person_role_rows(next, principal_id, Some(target.clone())).await?;
        transaction = next;
        let actions: Vec<A> = allowed(
            &rows.unwrap_or_default(),
            (Some(location_id), Some(target.clone())),
            &nodes,
            default_role,
        );
        if actions.contains(&A::VIEW) {
            locations.push(TargetGrants {
                snapshot_id,
                location_id,
                name: current["name"].as_str().unwrap_or_default().to_owned(),
                target,
                actions,
            });
        }
    }
    Ok((
        transaction,
        Some(PersonGrants {
            name,
            actions,
            locations,
        }),
    ))
}
