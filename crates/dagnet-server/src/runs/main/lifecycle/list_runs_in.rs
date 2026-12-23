//! `list_runs_in`: newest first after an optional cursor, optionally only the runs with a row for one node (queueing writes one per selected node), or the queue in claim order with each run's queue state.

use crate::runs::_helpers::lifecycle::reads::describe_runs;
use crate::runs::models::UnreadableRun;
use crate::runs::types::RunHost;
use crate::runs::types::RunsListing;
use dagnet_store::store::errors::ControlError;
use dagnet_store::store::models::ControlTransaction;
use uuid::Uuid;

/// Newest first after an optional cursor, optionally only the runs with a row for one node (queueing writes one per selected node), or the queue in claim order with each run's queue state. A row that can't be read is named by a marker rather than left out or failing the listing.
pub async fn list_runs_in<H: RunHost>(
    transaction: ControlTransaction,
    (location_id, target): (Uuid, &str),
    listing: RunsListing,
) -> Result<(ControlTransaction, (Vec<H::Record>, Vec<UnreadableRun>)), ControlError> {
    let (transaction, (runs, unreadable)) =
        crate::runs::main::history::list_runs::list_runs::<H::Record>(
            transaction,
            (location_id, target),
            &listing,
            (H::RUN_FIELDS, H::LISTED_NODE_KINDS),
        )
        .await?;
    let queue = matches!(listing, RunsListing::Queue(_));
    let (transaction, runs) =
        describe_runs::<H>(transaction, (location_id, target), runs, queue).await?;
    Ok((transaction, (runs, unreadable)))
}
