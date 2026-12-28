//! Bounded metadata projection; it never includes SQL, sampled rows or captured output.

use uuid::Uuid;

use crate::runs::_helpers::groups::lifecycle::live_group_counts;
use crate::runs::_helpers::lifecycle::cancellations::with_cancellations;
use crate::runs::_helpers::lifecycle::reason_codes::{reason_codes, scheduler_events};
use crate::runs::_helpers::lifecycle::started_exclusions::started_exclusions;
use crate::runs::_helpers::lifecycle::task_process_stops::task_process_stops;
use crate::runs::_helpers::lifecycle::waits::{node_waits, queue_states};
use crate::runs::types::RunHost;

use dagnet_store::store::errors::ControlError;
use dagnet_store::store::models::ControlTransaction;

/// What `runs` reads from beyond their own rows: version policies, failure causes, reason codes, cancellations, and the nodes each waits on, or with `queue`, its place in the queue.
pub(crate) async fn describe_runs<H: RunHost>(
    transaction: ControlTransaction,
    (location_id, target): (Uuid, &str),
    runs: Vec<H::Record>,
    queue: bool,
) -> Result<(ControlTransaction, Vec<H::Record>), ControlError> {
    let (transaction, runs) = H::describe_records(transaction, runs).await?;
    let (transaction, events) = scheduler_events::<H, _>(transaction, &runs).await?;
    let mut runs = H::describe_events(runs, &events)?;
    reason_codes::<H::ChangeRequest, _>(&mut runs, &events);
    started_exclusions(&mut runs, &events);
    task_process_stops::<H::Change, _>(&mut runs, &events);
    let transaction = with_cancellations::<H::ChangeRequest, _>(transaction, &mut runs).await?;
    let transaction = live_group_counts::<H, _>(transaction, &mut runs).await?;
    let transaction = if queue {
        queue_states::<H, _>(transaction, (location_id, target), &mut runs).await?
    } else {
        node_waits(transaction, (location_id, target), &mut runs).await?
    };
    Ok((transaction, runs))
}
