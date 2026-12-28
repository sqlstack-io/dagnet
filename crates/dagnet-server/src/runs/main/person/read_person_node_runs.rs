//! A node's run history needs view on every current node, as each run's node list does; it never includes captured output or error text.

use uuid::Uuid;

use crate::access::main::listing_read::listing_read;
use crate::api::models::DefaultRole;
use crate::runs::models::NodeRunRecord;
use crate::runs::types::RunHost;
use dagnet_auth::access::types::{AccessAction, AmbientGrant};
use dagnet_auth::credentials::models::AuditContext;
use dagnet_store::store::errors::ControlError;
use dagnet_store::store::models::ControlStore;

/// The runs that built one node in this target, newest first, at most `limit` (capped at 1000); a key no run built returns an empty list.
pub async fn read_person_node_runs<H: RunHost, A: AccessAction + Send + Sync>(
    store: &ControlStore,
    credentials: (&AuditContext, Uuid),
    (location_id, target, node_key): (Uuid, &str, &str),
    (limit, default_role): (u32, DefaultRole),
) -> Result<Vec<NodeRunRecord>, ControlError>
where
    DefaultRole: AmbientGrant<A>,
{
    listing_read::<A, _, _>(
        store,
        (credentials, default_role),
        (location_id, target),
        |transaction, _| async move {
            crate::runs::main::person::node_runs::node_runs::<H>(
                transaction,
                (location_id, target, node_key),
                limit,
                H::DEFAULT_SNAPSHOT_NAME,
            )
            .await
        },
    )
    .await
}
