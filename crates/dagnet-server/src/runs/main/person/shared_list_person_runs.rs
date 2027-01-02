//! Metadata reads hold live permission checks and results in the same transaction.

use uuid::Uuid;

use crate::api::models::DefaultRole;
use crate::runs::types::RunReadHost;
use dagnet_auth::access::types::{AccessAction, AmbientGrant};
use dagnet_auth::credentials::models::AuditContext;
use dagnet_store::store::errors::ControlError;
use dagnet_store::store::models::ControlStore;

use crate::access::main::listing_read::listing_read;
use crate::runs::_helpers::state::page::page_stamps;
use crate::runs::main::lifecycle::list_runs_in::list_runs_in;
use crate::runs::models::RunListing;
use crate::runs::types::{HeldHistory, RunRecordFields, RunsListing};

/// The target's runs, newest first, or its queue, as the person may see them; each row that can't be read is named in the host's log as well as in the listing.
pub(crate) async fn shared_list_person_runs<A: AccessAction + Send + Sync, H: RunReadHost>(
    (store, slot): (
        &ControlStore,
        crate::changes::types::ReadSlot<HeldHistory<H::Record>>,
    ),
    (context, principal_id): (&AuditContext, Uuid),
    (location_id, target, listing): (Uuid, &str, RunsListing),
    default_role: DefaultRole,
) -> Result<RunListing<H::Record>, ControlError>
where
    DefaultRole: AmbientGrant<A>,
{
    let share_history =
        !matches!(listing, RunsListing::Queue(_)) && std::sync::Arc::strong_count(&slot) > 1;
    let mut held = slot.lock().await;
    listing_read::<A, _, _>(
        store,
        ((context, principal_id), default_role),
        (location_id, target),
        |mut transaction, nodes| async move {
            let scope = (location_id,target);
            if let Some((_, previous)) = held.as_ref() {
                let current;
                (transaction,current) = page_stamps::<H>(transaction,scope,&Default::default(),previous.iter().map(|stamp|stamp.run_id)).await?;
                if current != *previous { *held = None; }
            }
            let (transaction, (runs, unreadable)) = if let Some(rows) = held.as_ref().and_then(|(page,_)| {
                Some((H::copy_run_page(&page.runs)?, page.unreadable.clone()))
            }) {
                (transaction, rows)
            } else {
                let (mut transaction, (runs, unreadable)) = list_runs_in::<H>(transaction, scope, listing).await?;
                if share_history && let Some(copy) = H::copy_run_page(&runs) {
                    let active = runs.iter().filter(|run| !run.status().is_terminal()).map(RunRecordFields::run_id);
                    let stamps;
                    (transaction,stamps) = page_stamps::<H>(transaction,scope,&Default::default(),active).await?;
                    *held = Some((RunListing { runs:copy, unreadable: unreadable.clone() },stamps));
                }
                (transaction, (runs, unreadable))
            };
            drop(held);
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
