//! The ticks running schedules are late on, for targets a person may see.

use chrono::{DateTime, Utc};
use uuid::Uuid;

use crate::acknowledgements::models::ProblemTier;
use crate::health::main::overdue_before::overdue_before;
use crate::problems::_helpers::problem_targets::tiered;
use crate::problems::models::OverdueTick;
use dagnet_store::store::errors::ControlError;
use dagnet_store::store::main::begin::begin;
use dagnet_store::store::main::commit::commit;
use dagnet_store::store::main::decode_row::decode_row;
use dagnet_store::store::main::query::query;
use dagnet_store::store::models::{ControlStore, Parameter, TransactionMode};

/// At most 100 late ticks per target, oldest first, each with `tier`.
pub(crate) async fn late_ticks(
    store: &ControlStore,
    targets: impl IntoIterator<Item = &(Uuid, String)>,
    (now, tier): (DateTime<Utc>, ProblemTier),
) -> Result<Vec<OverdueTick>, ControlError> {
    let mut overdue: Vec<OverdueTick> = Vec::new();
    let mut transaction = begin(store, TransactionMode::Read).await?;
    for (location_id, target) in targets {
        let (next, ticks) = query(
            transaction,
            "SELECT t.trigger_id, t.name, t.location_id, l.name AS location_name, t.target, \
             s.next_due_at AS scheduled_for FROM {prefix}triggers t \
             JOIN {prefix}trigger_state s ON s.trigger_id=t.trigger_id \
             JOIN {prefix}locations l ON l.location_id=t.location_id WHERE t.location_id=$1 AND t.target=$2 \
             AND t.kind='schedule' AND s.status='running' AND t.removed_in_snapshot_id IS NULL \
             AND s.next_due_at<$3 ORDER BY s.next_due_at, t.name LIMIT 100",
            vec![
                Parameter::Id(*location_id),
                Parameter::Text(target.clone()),
                Parameter::Time(overdue_before(now)),
            ],
        )
        .await?;
        transaction = next;
        overdue.extend(
            ticks
                .into_iter()
                .map(|row| decode_row(tiered(row, tier)))
                .collect::<Result<Vec<OverdueTick>, _>>()?,
        );
    }
    commit(transaction).await?;
    Ok(overdue)
}
