//! A run's lost-run blocks need view on every current node, as its node list does.

use uuid::Uuid;

use crate::api::models::DefaultRole;
use crate::lost_runs::models::{LostRunBlocks, StaleClaimTimeout};
use crate::runs::_helpers::lifecycle::person_run_read::person_run_read;
use crate::runs::main::lifecycle::lost_run_blocks::lost_run_blocks;
use crate::runs::types::RunHost;
use dagnet_auth::access::types::{AccessAction, AmbientGrant};
use dagnet_auth::credentials::models::AuditContext;
use dagnet_store::store::errors::ControlError;
use dagnet_store::store::models::ControlStore;

/// The lost runs still blocking nodes the run failed with `R015`, and the nodes it still blocks if it is lost itself, with when each block clears under `limit`; `None` when the run is not in this location and target.
pub(crate) async fn shared_read_person_lost_run_blocks<A: AccessAction + Send + Sync, H: RunHost>(
    (store, slot): (
        &ControlStore,
        crate::changes::types::ReadSlot<LostRunBlocks>,
    ),
    person: (&AuditContext, Uuid),
    run: (Uuid, &str, Uuid),
    (default_role, limit): (DefaultRole, StaleClaimTimeout),
) -> Result<Option<LostRunBlocks>, ControlError>
where
    DefaultRole: AmbientGrant<A>,
{
    let mut held = slot.lock().await;
    let (_, target, _) = run;
    person_run_read::<A, _, _, _>(
        store,
        (person, run),
        default_role,
        async |transaction, run_id| {
            let now = transaction.now;
            if let Some(blocks) = held.as_mut() {
                blocks.blocked_by.retain(|block| block.clears_at > now);
                blocks.blocking.take_if(|block| block.clears_at <= now);
                return Ok((transaction, blocks.clone()));
            }
            let (transaction, blocks) =
                lost_run_blocks::<H::Change>(transaction, (run_id, target, limit)).await?;
            *held = Some(blocks.clone());
            Ok((transaction, blocks))
        },
    )
    .await
}
