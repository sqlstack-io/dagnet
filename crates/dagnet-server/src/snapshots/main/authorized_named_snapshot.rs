//! Require both the scheduled target's listing grant and view on every node of the named version.
use crate::access::main::authorize_listing::authorize_listing;
use crate::access::models::Action;
use crate::api::models::DefaultRole;
use crate::snapshots::main::read_snapshot_keys::read_snapshot_keys;
use dagnet_auth::access::main::decisions::authorize_person::authorize_person;
use dagnet_auth::access::models::PermissionScope;
use dagnet_auth::credentials::models::AuditContext;
use dagnet_store::snapshots::{constants::DEFAULT, models::Target};
use dagnet_store::store::errors::ControlError;
use dagnet_store::store::main::{begin::begin, query::query};
use dagnet_store::store::models::{ControlStore, ControlTransaction, TransactionMode};
use uuid::Uuid;

pub(crate) async fn authorized_named_snapshot(
    store: &ControlStore,
    credentials: (&AuditContext, Uuid),
    (target, name): (&Target, &str),
    default_role: DefaultRole,
) -> Result<(ControlTransaction, Uuid, std::collections::BTreeSet<String>), ControlError> {
    let (tx, _) = authorize_listing::<Action>(
        begin(store, TransactionMode::Read).await?,
        credentials,
        (target.location_id, &target.target),
        default_role,
    )
    .await?;
    if name == DEFAULT {
        return Err(ControlError::Invalid(
            "Use the scheduled target for default".into(),
        ));
    }
    let (tx, rows) = query(tx,
        "SELECT snapshot_id FROM {prefix}publications WHERE location_id=$1 AND target=$2 AND name=$3 AND retired_at IS NULL AND generation IS NOT NULL ORDER BY generation DESC LIMIT 1",
        target.key(name)?).await?;
    let id = rows
        .first()
        .and_then(|row| row["snapshot_id"].as_str())
        .map(Uuid::parse_str)
        .transpose()
        .map_err(|error| ControlError::Schema(error.to_string()))?
        .ok_or_else(|| ControlError::Invalid("No compiled version of this snapshot".into()))?;
    let (tx, nodes) = read_snapshot_keys(tx, id).await?;
    let scope = PermissionScope {
        action: Action::View,
        location_id: Some(target.location_id),
        target: Some(target.target.clone()),
        nodes,
    };
    let (tx, _) = authorize_person(tx, credentials, &scope, default_role).await?;
    Ok((tx, id, scope.nodes))
}
