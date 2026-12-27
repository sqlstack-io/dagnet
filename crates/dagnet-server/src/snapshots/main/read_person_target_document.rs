//! A person reads one target-level document of the current snapshot only with view on every current node, like its publications.

use serde_json::Value;
use uuid::Uuid;

use crate::access::main::authorize_listing::authorize_listing;
use crate::api::models::DefaultRole;
use crate::snapshots::main::read_current_record::read_current_record;
use crate::snapshots::main::read_snapshot_documents::read_snapshot_documents;
use dagnet_auth::credentials::models::AuditContext;
use dagnet_store::store::errors::ControlError;
use dagnet_store::store::main::begin::begin;
use dagnet_store::store::main::commit::commit;
use dagnet_store::store::models::{ControlStore, TransactionMode};

/// The current snapshot's id and its document of `kind`, or none without a current snapshot or such a document; refused before any read unless the person may list the target. The caller decides which kinds are target-level.
pub async fn read_person_target_document<A>(
    store: &ControlStore,
    credentials: (&AuditContext, Uuid),
    (location_id, target, kind): (Uuid, &str, &str),
    default_role: DefaultRole,
) -> Result<Option<(Uuid, Value)>, ControlError>
where
    A: dagnet_auth::access::types::AccessAction + Send + Sync,
    DefaultRole: dagnet_auth::access::types::AmbientGrant<A>,
{
    let (transaction, _) = authorize_listing::<A>(
        begin(store, TransactionMode::Read).await?,
        credentials,
        (location_id, target),
        default_role,
    )
    .await?;
    let (transaction, snapshot) = read_current_record(transaction, (location_id, target)).await?;
    let Some(snapshot) = snapshot else {
        commit(transaction).await?;
        return Ok(None);
    };
    let (transaction, mut documents) =
        read_snapshot_documents(transaction, snapshot.snapshot_id, Some(&[kind])).await?;
    commit(transaction).await?;
    Ok(documents
        .remove(kind)
        .map(|document| (snapshot.snapshot_id, document)))
}
