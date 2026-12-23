//! `fail_unreadable_group_page`: in one transaction under the scheduler's lease, ask up to `MEMBER_CHANGES_PER_TURN` unfinished members of group `group_id` to cancel, and end the group failed once none is open; whether members are left for another turn.

use crate::runs::_helpers::groups::lifecycle::group_change;
use crate::runs::_helpers::lifecycle::unreadable::failed;
use crate::runs::constants::MEMBER_CHANGES_PER_TURN;
use crate::runs::types::{RunChangeKind, RunHost};
use dagnet_control::scheduler::main::check_lease::check_lease;
use dagnet_control::scheduler::models::SchedulerLease;
use dagnet_store::store::errors::ControlError;
use dagnet_store::store::main::begin::begin;
use dagnet_store::store::main::commit::commit;
use dagnet_store::store::main::query::query;
use dagnet_store::store::models::{ControlStore, LeaseStep, Parameter, TransactionMode};
use uuid::Uuid;

/// In one transaction under the scheduler's lease, ask up to `MEMBER_CHANGES_PER_TURN` unfinished members of group `group_id` to cancel, and end the group failed once none is open; whether members are left for another turn. A scheduler that stops between turns meets the same unreadable snapshot on its next pass, before it claims a member, and carries on. A member that never launched ends cancelled before launch, a running one is asked to stop.
pub async fn fail_unreadable_group_page<H: RunHost>(
    store: &ControlStore,
    lease: &SchedulerLease,
    group_id: Uuid,
) -> Result<bool, ControlError> {
    let mut transaction = check_lease(
        begin(store, TransactionMode::Write).await?,
        lease,
        LeaseStep {
            name: "cancelling the unreadable job group run",
            run_id: Some(group_id),
        },
    )
    .await?;
    let members;
    (transaction, members) = query(
        transaction,
        "SELECT run_id FROM {prefix}runs WHERE parent_run_id=$1 AND cancel_requested_at IS NULL \
         AND status IN ('queued','launched','running','unresponsive') ORDER BY run_id LIMIT $2",
        vec![
            Parameter::Id(group_id),
            Parameter::Integer(MEMBER_CHANGES_PER_TURN as i64),
        ],
    )
    .await?;
    let more = !members.is_empty();
    for member in members {
        let member_id: Uuid = serde_json::from_value(member["run_id"].clone())
            .map_err(|error| ControlError::Invalid(error.to_string()))?;
        transaction = group_change::<H>(
            transaction,
            (
                member_id,
                H::Change::cancel_requested("system:group".into(), H::UNREADABLE_SNAPSHOT.into()),
            ),
            lease.origin.as_deref(),
        )
        .await?;
    }
    if !more {
        let locking = if transaction.is_postgres() {
            " FOR NO KEY UPDATE SKIP LOCKED"
        } else {
            ""
        };
        let open;
        (transaction, open) = query(
            transaction,
            &format!("SELECT 1 AS open FROM {{prefix}}runs WHERE run_id=$1 AND status IN ('queued','launched','running','unresponsive') \
             AND NOT EXISTS (SELECT 1 FROM {{prefix}}runs m WHERE m.parent_run_id=$1 \
             AND m.status IN ('queued','launched','running','unresponsive')){locking}"),
            vec![Parameter::Id(group_id)],
        )
        .await?;
        if !open.is_empty() {
            transaction = group_change::<H>(
                transaction,
                (group_id, failed::<H>()),
                lease.origin.as_deref(),
            )
            .await?;
        }
    }
    commit(
        check_lease(
            transaction,
            lease,
            LeaseStep {
                name: "cancelling the unreadable job group run",
                run_id: Some(group_id),
            },
        )
        .await?,
    )
    .await?;
    Ok(more)
}
