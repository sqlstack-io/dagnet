//! One read of a target's current publication by a person who may list every node of it.

use std::future::Future;
use std::sync::Arc;

use uuid::Uuid;

use crate::access::main::listing_read::listing_read;
use crate::api::models::DefaultRole;
use crate::runs::types::SelectionHost;
use crate::snapshots::main::read_current_record::read_current_record;
use dagnet_auth::access::types::{AccessAction, AmbientGrant};
use dagnet_auth::credentials::models::AuditContext;
use dagnet_store::store::errors::ControlError;
use dagnet_store::store::models::{ControlStore, ControlTransaction};

/// Authorize the person to view the whole target, then run `read` with its current snapshot ID and publication, or `None` before the first one.
pub(crate) async fn viewed_publication<A, H, T, Read>(
    store: &ControlStore,
    (host, credentials, default_role): (&H, (&AuditContext, Uuid), DefaultRole),
    scope: (Uuid, &str),
    read: impl FnOnce(ControlTransaction, Option<(Uuid, Arc<H::Publication>)>) -> Read,
) -> Result<T, ControlError>
where
    A: AccessAction + Send + Sync,
    H: SelectionHost,
    DefaultRole: AmbientGrant<A>,
    Read: Future<Output = Result<(ControlTransaction, T), ControlError>>,
{
    listing_read::<A, _, _>(
        store,
        (credentials, default_role),
        scope,
        |transaction, _| async move {
            let (transaction, snapshot) = read_current_record(transaction, scope).await?;
            let Some(snapshot) = snapshot else {
                return read(transaction, None).await;
            };
            let (transaction, publication) = host
                .publication(transaction, (scope, snapshot.snapshot_id))
                .await?;
            read(transaction, Some((snapshot.snapshot_id, publication))).await
        },
    )
    .await
}
