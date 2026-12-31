//! Fail one run or group whose pinned snapshot or own stored record can't be read, with the normal failed status and events, so scheduling carries on for everything else.

use crate::runs::main::lifecycle::fail_unreadable_group_page::fail_unreadable_group_page;
use std::time::{Duration, Instant};

use uuid::Uuid;

use crate::runs::main::lifecycle::change_run_in::change_run_in;
use crate::runs::models::RunAuthority;
use crate::runs::models::RunOutcome;
use crate::runs::models::RunReasonCode;
use crate::runs::types::{ChangeRequestFields, RunChangeKind, RunHost};
use dagnet_control::scheduler::constants::RENEW_INTERVAL_SECONDS;
use dagnet_control::scheduler::main::check_lease::check_lease;
use dagnet_control::scheduler::main::renew_lease::renew_lease;
use dagnet_control::scheduler::models::SchedulerLease;
use dagnet_store::store::errors::ControlError;
use dagnet_store::store::main::begin::begin;
use dagnet_store::store::main::commit::commit;
use dagnet_store::store::main::query::query;
use dagnet_store::store::models::{ControlStore, ControlTransaction, LeaseStep, TransactionMode};

/// The run's failure, as the scheduler records it.
pub(crate) fn failed<H: RunHost>() -> H::Change {
    failed_with::<H>(
        H::UNREADABLE_SNAPSHOT.into(),
        RunReasonCode::SnapshotUnreadable,
    )
}

fn failed_with<H: RunHost>(reason: String, reason_code: RunReasonCode) -> H::Change {
    H::Change::run_ended(RunOutcome::Failed, reason, Some(reason_code))
}

/// End the queued run `run_id`, whose stored record no longer decodes, failed with `detail`, in the claim's transaction under the scheduler's lease. The caller logs it once that transaction commits.
pub(crate) async fn fail_unreadable_record<H: RunHost>(
    transaction: ControlTransaction,
    lease: &SchedulerLease,
    (run_id, detail): (Uuid, &str),
) -> Result<ControlTransaction, ControlError> {
    fail_queued::<H>(
        transaction,
        lease,
        (run_id, b"unreadable-run-record"),
        (
            format!("{}: {detail}", H::RUN_RECORD_UNREADABLE),
            RunReasonCode::RunRecordUnreadable,
        ),
    )
    .await
}

/// Under the savepoint `candidate_claim`, end the queued run `run_id` failed before launch when another SQLBuild release than the server's published its snapshot `snapshot_id`, rolling the savepoint back and releasing it; whether it did.
pub(crate) async fn fail_other_release<H: RunHost>(
    transaction: ControlTransaction,
    lease: &SchedulerLease,
    (run_id, snapshot_id): (Uuid, Uuid),
) -> Result<(ControlTransaction, bool), ControlError> {
    let (transaction, reason) = H::release_mismatch(transaction, snapshot_id).await?;
    let Some(reason) = reason else {
        return Ok((transaction, false));
    };
    let (transaction, _) =
        query(transaction, "ROLLBACK TO SAVEPOINT candidate_claim", vec![]).await?;
    let (transaction, _) = query(transaction, "RELEASE SAVEPOINT candidate_claim", vec![]).await?;
    let transaction = fail_queued::<H>(
        transaction,
        lease,
        (run_id, b"other-release-snapshot"),
        (reason, RunReasonCode::ReleaseMismatch),
    )
    .await?;
    Ok((transaction, true))
}

/// End the queued run `run_id` failed with `reason` and `code` under the scheduler's lease; `cause` names the change, so a retried claim records it once.
pub(crate) async fn fail_queued<H: RunHost>(
    transaction: ControlTransaction,
    lease: &SchedulerLease,
    (run_id, cause): (Uuid, &[u8]),
    (reason, code): (String, RunReasonCode),
) -> Result<ControlTransaction, ControlError> {
    let (transaction, _) = change_run_in::<H>(
        transaction,
        (
            RunAuthority::Scheduler(lease),
            &H::ChangeRequest::server_change(
                Uuid::new_v5(&run_id, cause),
                (run_id, None),
                failed_with::<H>(reason, code),
            ),
        ),
        None,
    )
    .await?;
    Ok(transaction)
}

/// Report a failed record only after the scheduler has committed the failure.
pub(crate) fn logged_unreadable_records<H: RunHost>(failed: Option<(Uuid, String)>) {
    if let Some((run_id, detail)) = failed {
        H::log(&format!(
            "run {run_id}: its stored record can't be read, so the scheduler failed it: {detail}"
        ));
    }
}

/// End the unclaimed run `run_id` failed, in its own transaction under the scheduler's lease.
pub(crate) async fn fail_unreadable_run<H: RunHost>(
    store: &ControlStore,
    lease: &SchedulerLease,
    run_id: Uuid,
) -> Result<(), ControlError> {
    let transaction = check_lease(
        begin(store, TransactionMode::Write).await?,
        lease,
        LeaseStep {
            name: "failing the unreadable run",
            run_id: Some(run_id),
        },
    )
    .await?;
    let (transaction, _) = change_run_in::<H>(
        transaction,
        (
            RunAuthority::Scheduler(lease),
            &H::ChangeRequest::server_change(
                Uuid::new_v5(&run_id, b"unreadable-snapshot"),
                (run_id, None),
                failed::<H>(),
            ),
        ),
        None,
    )
    .await?;
    commit(
        check_lease(
            transaction,
            lease,
            LeaseStep {
                name: "failing the unreadable run",
                run_id: Some(run_id),
            },
        )
        .await?,
    )
    .await
}

/// Fail group `group_id`, whose snapshot can't be read, under the scheduler's lease, a page of members per writer turn so other writers go between turns. The group ends failed only once no member is open, so a member still running keeps its job concurrency slots until it ends; a later pass, which meets the same unreadable snapshot, finishes the group.
pub(crate) async fn fail_unreadable_group<H: RunHost>(
    store: &ControlStore,
    lease: &SchedulerLease,
    group_id: Uuid,
) -> Result<(), ControlError> {
    let mut renewed = Instant::now();
    while fail_unreadable_group_page::<H>(store, lease, group_id).await? {
        if renewed.elapsed() >= Duration::from_secs(RENEW_INTERVAL_SECONDS) {
            renew_lease(store, lease).await?;
            renewed = Instant::now();
        }
    }
    Ok(())
}
