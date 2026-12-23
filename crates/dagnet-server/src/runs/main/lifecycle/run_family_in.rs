//! `run_family_in`: a run and the runs its page shows beside it, changed since `since`; `None` when the run is not in this location and target.

use crate::runs::_helpers::lifecycle::reads::describe_runs;
use crate::runs::models::FamilyPage;
use crate::runs::types::RunHost;
use dagnet_store::store::errors::ControlError;
use dagnet_store::store::models::ControlTransaction;
use uuid::Uuid;

/// A run and the runs its page shows beside it, changed since `since`; `None` when the run is not in this location and target. The family is read whole, a few rows, and only the runs the answer brings are described: each run whose version moved past `since`, and each group run or claimed run not ended. Those change while under way without an event that moves their version (heartbeats, waits another run clears, what members tell their group); a run still waiting in the queue, or ended, changes only by its own events. A `since` newer than the family's version gets every run, marked full.
pub async fn run_family_in<H: RunHost>(
    transaction: ControlTransaction,
    (location_id, target): (Uuid, &str),
    (run_id, since): (Uuid, Option<i64>),
) -> Result<(ControlTransaction, Option<FamilyPage<H::Record>>), ControlError> {
    let (transaction, page) = crate::runs::main::history::run_family::run_family::<H::Record>(
        transaction,
        (location_id, target),
        (run_id, since),
        H::RUN_FIELDS,
    )
    .await?;
    let Some(mut page) = page else {
        return Ok((transaction, None));
    };
    let runs = std::mem::take(&mut page.runs);
    let (transaction, runs) =
        describe_runs::<H>(transaction, (location_id, target), runs, false).await?;
    page.runs = runs;
    Ok((transaction, Some(page)))
}
