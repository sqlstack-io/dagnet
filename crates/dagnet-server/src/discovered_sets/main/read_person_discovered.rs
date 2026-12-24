//! A target's current discovered sets as a person reads them back, for example after a deploy.

use std::collections::BTreeMap;

use uuid::Uuid;

use crate::api::models::DefaultRole;
use crate::discovered_sets::_helpers::readback::discovered_readback;
use crate::discovered_sets::_helpers::viewable::{viewable_nodes, viewable_sets};
use crate::discovered_sets::constants::{DISCOVERED_ASSETS_DOCUMENT, DISCOVERED_DOCUMENT};
use crate::discovered_sets::models::DiscoveredReadback;
use crate::discovered_sets::types::DiscoveredSets;
use crate::snapshots::main::read_current_record::read_current_record;
use crate::snapshots::main::read_snapshot_documents::read_snapshot_documents;
use dagnet_auth::access::main::decisions::begin_authorized::begin_authorized;
use dagnet_auth::access::models::PermissionScope;
use dagnet_auth::access::types::{AccessAction, AmbientGrant};
use dagnet_auth::credentials::models::AuditContext;
use dagnet_store::store::errors::ControlError;
use dagnet_store::store::main::begin::begin;
use dagnet_store::store::main::commit::commit;
use dagnet_store::store::models::{ControlStore, TransactionMode};

/// Each set's status, fetch time, digest and tags in the current snapshot; `None` before a publication. A person who may view only some of the snapshot's nodes sees only those nodes, and the sets and assets they come from. Without a person, the caller is anonymous where the server allows republish without credentials.
pub async fn read_person_discovered<A: AccessAction>(
    store: &ControlStore,
    (context, credentials): (&AuditContext, Option<Uuid>),
    (location_id, target): (Uuid, &str),
    default_role: DefaultRole,
) -> Result<Option<DiscoveredReadback>, ControlError>
where
    DefaultRole: AmbientGrant<A>,
{
    let transaction = match credentials {
        Some(principal_id) => {
            begin_authorized(
                (store, TransactionMode::Read),
                (context, principal_id),
                &PermissionScope::action(A::VIEW, Some((location_id, target))),
                default_role,
            )
            .await?
            .0
        }
        None => begin(store, TransactionMode::Read).await?,
    };
    let (transaction, snapshot) = read_current_record(transaction, (location_id, target)).await?;
    let Some(snapshot) = snapshot else {
        commit(transaction).await?;
        return Ok(None);
    };
    let (transaction, documents) = read_snapshot_documents(
        transaction,
        snapshot.snapshot_id,
        Some(&[DISCOVERED_DOCUMENT, DISCOVERED_ASSETS_DOCUMENT]),
    )
    .await?;
    let (transaction, viewable) = match credentials {
        Some(principal_id) => {
            viewable_nodes::<A>(
                transaction,
                (principal_id, default_role),
                (location_id, target, snapshot.snapshot_id),
            )
            .await?
        }
        None => (transaction, None),
    };
    commit(transaction).await?;
    let sets: DiscoveredSets = match documents.get(DISCOVERED_DOCUMENT) {
        Some(document) => serde_json::from_value(document.clone()).map_err(|error| {
            ControlError::Invalid(format!(
                "the snapshot's discovered sets are unreadable: {error}"
            ))
        })?,
        None => DiscoveredSets::new(),
    };
    let assets: BTreeMap<String, Vec<String>> = match documents.get(DISCOVERED_ASSETS_DOCUMENT) {
        Some(document) => serde_json::from_value(document.clone()).map_err(|error| {
            ControlError::Invalid(format!(
                "the snapshot's discovered set assets are unreadable: {error}"
            ))
        })?,
        None => BTreeMap::new(),
    };
    Ok(Some(DiscoveredReadback {
        snapshot_id: snapshot.snapshot_id,
        generation: snapshot.generation,
        published_at: snapshot.published_at,
        sets: viewable_sets(discovered_readback(&sets, &assets), viewable.as_ref()),
    }))
}
