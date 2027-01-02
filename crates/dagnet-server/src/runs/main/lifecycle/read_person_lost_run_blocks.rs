//! A run's lost-run blocks need view on every current node, as its node list does.

use uuid::Uuid;

use crate::api::models::DefaultRole;
use crate::lost_runs::models::{LostRunBlocks, StaleClaimTimeout};
use crate::runs::types::RunHost;
use dagnet_auth::access::types::{AccessAction, AmbientGrant};
use dagnet_auth::credentials::models::AuditContext;
use dagnet_store::store::errors::ControlError;
use dagnet_store::store::models::ControlStore;

/// The lost runs still blocking nodes the run failed with `R015`, and the nodes it still blocks if it is lost itself, with when each block clears under `limit`; `None` when the run is not in this location and target.
pub async fn read_person_lost_run_blocks<A: AccessAction + Send + Sync, H: RunHost>(
    store: &ControlStore,
    person: (&AuditContext, Uuid),
    run: (Uuid, &str, Uuid),
    (default_role, limit): (DefaultRole, StaleClaimTimeout),
) -> Result<Option<LostRunBlocks>, ControlError>
where
    DefaultRole: AmbientGrant<A>,
{
    super::shared_read_person_lost_run_blocks::shared_read_person_lost_run_blocks::<A, H>(
        (store, Default::default()),
        person,
        run,
        (default_role, limit),
    )
    .await
}
