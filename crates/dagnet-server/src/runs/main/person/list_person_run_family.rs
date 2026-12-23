//! A run and the runs its page shows beside it, under the same listing check as the run list.

use uuid::Uuid;

use crate::api::models::DefaultRole;
use crate::runs::types::RunReadHost;
use dagnet_auth::access::types::{AccessAction, AmbientGrant};
use dagnet_auth::credentials::models::AuditContext;
use dagnet_store::store::errors::ControlError;
use dagnet_store::store::models::ControlStore;

use crate::access::main::listing_read::listing_read;
use crate::runs::main::lifecycle::run_family_in::run_family_in;
use crate::runs::models::FamilyPage;

/// A run and the runs its page shows beside it, changed since version `since`, or all of them without one; `None` when the run is not in this location and target. Authorization runs first either way.
pub async fn list_person_run_family<A: AccessAction + Send + Sync, H: RunReadHost>(
    store: &ControlStore,
    (context, principal_id): (&AuditContext, Uuid),
    ((location_id, target, run_id), since): ((Uuid, &str, Uuid), Option<i64>),
    default_role: DefaultRole,
) -> Result<Option<FamilyPage<H::Record>>, ControlError>
where
    DefaultRole: AmbientGrant<A>,
{
    listing_read::<A, _, _>(
        store,
        ((context, principal_id), default_role),
        (location_id, target),
        |transaction, nodes| async move {
            let (transaction, family) =
                run_family_in::<H>(transaction, (location_id, target), (run_id, since)).await?;
            let Some(mut family) = family else {
                return Ok((transaction, None));
            };
            let (transaction, shown) = H::shown_runs(
                transaction,
                principal_id,
                (location_id, target, nodes),
                family.runs,
            )
            .await?;
            family.runs = shown;
            Ok((transaction, Some(family)))
        },
    )
    .await
}
