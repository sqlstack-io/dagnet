//! A person reads one node's source from the current snapshot, when they may view that node.

use uuid::Uuid;

use crate::access::main::listing_read::listing_read;
use crate::api::models::DefaultRole;
use crate::declarations::models::NodeCode;
use crate::snapshots::main::read_current_record::read_current_record;
use dagnet_auth::access::types::{AccessAction, AmbientGrant};
use dagnet_auth::credentials::models::AuditContext;
use dagnet_store::store::errors::ControlError;
use dagnet_store::store::models::ControlStore;

/// The node's own lines from its file, or none without a current snapshot, a view of the node or a published source.
pub async fn read_person_node_code<A: AccessAction + Send + Sync>(
    store: &ControlStore,
    credentials: (&AuditContext, Uuid),
    (location_id, target, node_key): (Uuid, &str, &str),
    default_role: DefaultRole,
) -> Result<Option<NodeCode>, ControlError>
where
    DefaultRole: AmbientGrant<A>,
{
    listing_read::<A, _, _>(
        store,
        (credentials, default_role),
        (location_id, target),
        |transaction, visible| async move {
            if !visible.contains(node_key) {
                return Ok((transaction, None));
            }
            let (transaction, snapshot) =
                read_current_record(transaction, (location_id, target)).await?;
            let Some(snapshot) = snapshot else {
                return Ok((transaction, None));
            };
            crate::declarations::main::node_code::node_code(
                transaction,
                snapshot.snapshot_id,
                node_key,
            )
            .await
        },
    )
    .await
}
