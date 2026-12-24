//! The project's variables on a target's current publication, for a person who may view it.

use uuid::Uuid;

use crate::access::main::listing_read::listing_read;
use crate::api::models::DefaultRole;
use crate::runs::models::SelectionVariables;
use crate::runs::types::SelectionHost;
use crate::snapshots::main::read_current_record::read_current_record;
use dagnet_auth::access::types::{AccessAction, AmbientGrant};
use dagnet_auth::credentials::models::AuditContext;
use dagnet_store::store::errors::ControlError;
use dagnet_store::store::models::ControlStore;

/// Every variable the host reports for the current publication, by name; empty before the first one.
pub async fn read_selection_variables<A: AccessAction + Send + Sync, H: SelectionHost>(
    store: &ControlStore,
    (host, (context, principal)): (&H, (&AuditContext, Uuid)),
    scope: (Uuid, &str),
    default_role: DefaultRole,
) -> Result<SelectionVariables, ControlError>
where
    DefaultRole: AmbientGrant<A>,
{
    listing_read::<A, _, _>(
        store,
        ((context, principal), default_role),
        scope,
        |transaction, nodes| async move {
            let (transaction, snapshot) = read_current_record(transaction, scope).await?;
            let Some(snapshot) = snapshot else {
                return Ok((transaction, SelectionVariables::default()));
            };
            host.variables(transaction, (principal, scope, nodes), snapshot.snapshot_id)
                .await
        },
    )
    .await
}
