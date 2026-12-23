//! A run's changed nodes need the same view as its node list.

use uuid::Uuid;

use crate::api::models::DefaultRole;
use crate::runs::types::RunReadHost;
use dagnet_auth::access::types::{AccessAction, AmbientGrant};
use dagnet_auth::credentials::models::AuditContext;
use dagnet_store::store::errors::ControlError;
use dagnet_store::store::models::ControlStore;

use crate::runs::_helpers::lifecycle::person_run_read::person_run_read;
use crate::runs::main::lifecycle::node_changes_in::node_changes_in;
use crate::runs::models::RunNodeChanges;

/// The nodes changed since version `since`, or every node without one; `None` when the run is not in this location and target. Authorization runs first either way.
pub async fn list_person_node_changes<A: AccessAction + Send + Sync, H: RunReadHost>(
    store: &ControlStore,
    person: (&AuditContext, Uuid),
    (run, since): ((Uuid, &str, Uuid), Option<i64>),
    default_role: DefaultRole,
) -> Result<Option<RunNodeChanges<H::RunNodes>>, ControlError>
where
    DefaultRole: AmbientGrant<A>,
{
    person_run_read::<A, _, _, _>(
        store,
        (person, run),
        default_role,
        |transaction, run_id| async move {
            let (transaction, (version, full, runs)) =
                node_changes_in::<H>(transaction, (run_id, since)).await?;
            Ok((
                transaction,
                RunNodeChanges {
                    version,
                    full,
                    runs,
                },
            ))
        },
    )
    .await
}
