//! Metadata reads hold live permission checks and results in the same transaction.

use uuid::Uuid;

use crate::api::models::DefaultRole;
use crate::runs::types::RunReadHost;
use dagnet_auth::access::types::{AccessAction, AmbientGrant};
use dagnet_auth::credentials::models::AuditContext;
use dagnet_store::store::errors::ControlError;
use dagnet_store::store::models::ControlStore;

use crate::access::main::listing_read::listing_read;
use crate::runs::main::lifecycle::list_runs_in::list_runs_in;
use crate::runs::models::RunListing;
use crate::runs::types::RunsListing;

/// The target's runs, newest first, or its queue, as the person may see them; each row that can't be read is named in the host's log as well as in the listing.
pub async fn list_person_runs<A: AccessAction + Send + Sync, H: RunReadHost>(
    store: &ControlStore,
    (context, principal_id): (&AuditContext, Uuid),
    (location_id, target, listing): (Uuid, &str, RunsListing),
    default_role: DefaultRole,
) -> Result<RunListing<H::Record>, ControlError>
where
    DefaultRole: AmbientGrant<A>,
{
    listing_read::<A, _, _>(
        store,
        ((context, principal_id), default_role),
        (location_id, target),
        |transaction, nodes| async move {
            let (transaction, (runs, unreadable)) =
                list_runs_in::<H>(transaction, (location_id, target), listing).await?;
            let (transaction, runs) =
                H::shown_runs(transaction, principal_id, (location_id, target, nodes), runs).await?;
            for run in &unreadable {
                H::log(&format!(
                    "run {} of location {location_id}, target {target}: its stored row can't be read, so run listings name it as unreadable: {}",
                    run.run_id, run.error
                ));
            }
            Ok((transaction, RunListing { runs, unreadable }))
        },
    )
    .await
}
