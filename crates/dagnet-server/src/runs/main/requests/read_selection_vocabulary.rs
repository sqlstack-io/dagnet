//! The values each selector type takes in a target's current publication, for a person who may view it.

use uuid::Uuid;

use crate::api::models::DefaultRole;
use crate::runs::_helpers::requests::viewed_publication::viewed_publication;
use crate::runs::types::SelectionHost;
use dagnet_auth::access::types::{AccessAction, AmbientGrant};
use dagnet_auth::credentials::models::AuditContext;
use dagnet_store::store::errors::ControlError;
use dagnet_store::store::models::ControlStore;

/// The host's vocabulary of the current publication; its default before the first one.
pub async fn read_selection_vocabulary<A: AccessAction + Send + Sync, H: SelectionHost>(
    store: &ControlStore,
    (host, credentials): (&H, (&AuditContext, Uuid)),
    scope: (Uuid, &str),
    default_role: DefaultRole,
) -> Result<H::Vocabulary, ControlError>
where
    DefaultRole: AmbientGrant<A>,
{
    let current = viewed_publication::<A, H, _, _>(
        store,
        (host, credentials, default_role),
        scope,
        |transaction, current| async move { Ok((transaction, current)) },
    )
    .await?;
    match current {
        Some((snapshot_id, publication)) => host.vocabulary((snapshot_id, &publication)).await,
        None => Ok(H::Vocabulary::default()),
    }
}
