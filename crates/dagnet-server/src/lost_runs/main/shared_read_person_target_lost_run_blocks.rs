//! The lost runs blocking nodes on a target need live view over the whole target, as its maintenance history does.

use uuid::Uuid;

use crate::access::main::listing_read::listing_read;
use crate::api::models::DefaultRole;
use crate::lost_runs::models::{LostRunBlock, StaleClaimTimeout};
use crate::runs::main::lifecycle::target_lost_run_blocks::target_lost_run_blocks;
use crate::runs::types::RunHost;
use dagnet_auth::access::types::{AccessAction, AmbientGrant};
use dagnet_auth::credentials::models::AuditContext;
use dagnet_store::store::errors::ControlError;
use dagnet_store::store::models::ControlStore;

/// Every lost run in location `location_id` still blocking nodes on `target`, with when each block clears under `limit`, the oldest loss first.
pub(crate) async fn shared_read_person_target_lost_run_blocks<
    A: AccessAction + Send + Sync,
    H: RunHost,
>(
    (store, slot): (
        &ControlStore,
        crate::changes::types::ReadSlot<Vec<LostRunBlock>>,
    ),
    person: (&AuditContext, Uuid),
    (location_id, target): (Uuid, &str),
    (default_role, limit): (DefaultRole, StaleClaimTimeout),
) -> Result<Vec<LostRunBlock>, ControlError>
where
    DefaultRole: AmbientGrant<A>,
{
    let mut held = slot.lock().await;
    listing_read::<A, _, _>(
        store,
        (person, default_role),
        (location_id, target),
        |transaction, _| async move {
            if let Some(blocks) = held.as_mut() {
                blocks.retain(|block| block.clears_at > transaction.now);
                return Ok((transaction, blocks.clone()));
            }
            let (transaction, blocks) =
                target_lost_run_blocks::<H::Change>(transaction, (location_id, target, limit))
                    .await?;
            *held = Some(blocks.clone());
            Ok((transaction, blocks))
        },
    )
    .await
}
