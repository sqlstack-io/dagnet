//! The lost runs blocking nodes on a target need live view over the whole target, as its maintenance history does.

use uuid::Uuid;

use crate::api::models::DefaultRole;
use crate::lost_runs::models::{LostRunBlock, StaleClaimTimeout};
use crate::runs::types::RunHost;
use dagnet_auth::access::types::{AccessAction, AmbientGrant};
use dagnet_auth::credentials::models::AuditContext;
use dagnet_store::store::errors::ControlError;
use dagnet_store::store::models::ControlStore;

/// Every lost run in location `location_id` still blocking nodes on `target`, with when each block clears under `limit`, the oldest loss first.
pub async fn read_person_target_lost_run_blocks<A: AccessAction + Send + Sync, H: RunHost>(
    store: &ControlStore,
    person: (&AuditContext, Uuid),
    (location_id, target): (Uuid, &str),
    (default_role, limit): (DefaultRole, StaleClaimTimeout),
) -> Result<Vec<LostRunBlock>, ControlError>
where
    DefaultRole: AmbientGrant<A>,
{
    super::shared_read_person_target_lost_run_blocks::shared_read_person_target_lost_run_blocks::<
        A,
        H,
    >(
        (store, Default::default()),
        person,
        (location_id, target),
        (default_role, limit),
    )
    .await
}
