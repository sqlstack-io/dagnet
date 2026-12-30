//! Queued fake runs at published snapshots, the scheduler ending a claimed run, and who holds and waits for each node.

use crate::runs::helpers::{FAKE_RELEASE, TARGET};
use crate::runs::test_types::{
    FakeChange, FakeChangeRequest, FakeClaim, FakeHost, FakeRecord, FakeRequest,
};
use chrono::{TimeDelta, Utc};
use dagnet_control::scheduler::models::SchedulerLease;
use dagnet_server::runs::constants::{NODE_WAITS_CLEARED_EVENT, NODE_WAITS_EVENT};
use dagnet_server::runs::main::execution::change_run_batch::change_run_batch;
use dagnet_server::runs::main::lifecycle::list_runs_in::list_runs_in;
use dagnet_server::runs::main::lifecycle::queue_members::queue_members;
use dagnet_server::runs::models::{RunAuthority, RunOutcome, RunReasonCode, UnreadableRun};
use dagnet_server::runs::types::{RunProcessClaim, RunsListing};
use dagnet_store::store::main::begin::begin;
use dagnet_store::store::main::commit::commit;
use dagnet_store::store::main::query::query;
use dagnet_store::store::main::write::write;
use dagnet_store::store::models::{ControlStore, Parameter, TransactionMode};
use std::collections::{BTreeMap, BTreeSet};
use uuid::Uuid;

/// Publish a snapshot of `target` at `location_id` and make it current: its ID.
pub(crate) async fn published_snapshot(store: &ControlStore, scope: (Uuid, &str)) -> Uuid {
    published_by(store, scope, FAKE_RELEASE).await
}

/// Publish a snapshot of `target` at `location_id` from release `release` and make it current: its ID.
pub(crate) async fn published_by(
    store: &ControlStore,
    (location_id, target): (Uuid, &str),
    release: &'static str,
) -> Uuid {
    let snapshot_id = Uuid::now_v7();
    let target = target.to_owned();
    write(store, move |transaction| async move {
        let now = transaction.now;
        let (transaction, _) = query(
            transaction,
            "INSERT INTO {prefix}snapshots (snapshot_id, location_id, target, generation, git_dirty, \
             environment_hash, {prefix}version, manifest_digest, published_at) \
             VALUES ($1, $2, $3, 1, $4, 'e', $6, 'm', $5)",
            vec![
                Parameter::Id(snapshot_id),
                Parameter::Id(location_id),
                Parameter::Text(target.clone()),
                Parameter::Boolean(false),
                Parameter::Time(now),
                Parameter::Text(release.into()),
            ],
        )
        .await?;
        query(
            transaction,
            "INSERT INTO {prefix}current_snapshots (location_id, target, snapshot_id) VALUES ($1, $2, $3)",
            vec![
                Parameter::Id(location_id),
                Parameter::Text(target),
                Parameter::Id(snapshot_id),
            ],
        )
        .await
    })
    .await
    .expect("publish the snapshot");
    snapshot_id
}

/// Run number `id` of `nodes` at `priority`, on the snapshot in `scope`, at the default target.
pub(crate) fn fake_request(
    (location_id, snapshot_id): (Uuid, Uuid),
    id: u128,
    priority: i64,
    nodes: &[&str],
) -> FakeRequest {
    FakeRequest {
        run_id: Uuid::from_u128(id),
        snapshot_id,
        location_id,
        target: TARGET.into(),
        selection: nodes.iter().map(|node| (*node).to_owned()).collect(),
        requested_by: "tester".into(),
        priority,
        job_key: None,
        job_concurrency_limits: BTreeMap::new(),
        retry: None,
        stale_reads: Vec::new(),
        group: None,
        parent_run_id: None,
        exclusive: false,
        member_attempt: None,
        rerun_of_run_id: None,
        chain_run_id: None,
        origin: None,
    }
}

/// Queue `requests` as frozen, in order, ten per writer turn so a long backlog stays within the writer's statement budget.
pub(crate) async fn queue_fake(store: &ControlStore, requests: &[FakeRequest]) {
    for batch in requests.chunks(10) {
        let transaction = begin(store, TransactionMode::Write).await.expect("begin");
        let transaction = queue_members::<FakeHost>(transaction, batch.iter().collect())
            .await
            .expect("queue the runs");
        commit(transaction).await.expect("commit the runs");
    }
}

/// The scheduler ends a claimed run failed, as when its run process is lost.
pub(crate) async fn lose(store: &ControlStore, lease: &SchedulerLease, claim: &FakeClaim) {
    let change = FakeChangeRequest {
        event_id: Uuid::new_v5(&claim.claim_id(), b"test-lost"),
        run_id: claim.request.run_id,
        claim_id: Some(claim.claim_id()),
        change: FakeChange::Finished {
            outcome: RunOutcome::Failed,
            reason: "synthetic run process exit".into(),
            reason_code: Some(RunReasonCode::RunProcessLost),
            exit_code: None,
        },
    };
    let applied =
        change_run_batch::<FakeHost>(store, (RunAuthority::Scheduler(lease), &[change]), None)
            .await
            .expect("end the run");
    assert_eq!(applied, [true], "the scheduler ends the run once");
}

/// Each written node's holding run, by run number.
pub(crate) async fn holders(store: &ControlStore) -> BTreeMap<String, u128> {
    claim_rows(store, "SELECT node_key, run_id FROM {prefix}write_claims")
        .await
        .into_iter()
        .collect()
}

/// Each node's waiting runs, by run number, in the order they were claimed.
pub(crate) async fn waiters(store: &ControlStore) -> BTreeMap<String, Vec<u128>> {
    let mut waiting: BTreeMap<String, Vec<u128>> = BTreeMap::new();
    for (node, run) in claim_rows(
        store,
        "SELECT node_key, run_id FROM {prefix}write_claim_waits ORDER BY claimed_storage_id",
    )
    .await
    {
        waiting.entry(node).or_default().push(run);
    }
    waiting
}

/// How many events of `event_type` the run log holds.
pub(crate) async fn event_count(store: &ControlStore, event_type: &'static str) -> usize {
    write(store, move |transaction| async move {
        query(
            transaction,
            "SELECT event_id FROM {prefix}lifecycle_event_log WHERE event_type=$1",
            vec![Parameter::Text(event_type.into())],
        )
        .await
    })
    .await
    .expect("read the run log")
    .len()
}

/// The runs in `status`, by run number.
pub(crate) async fn runs_in(store: &ControlStore, status: &'static str) -> BTreeSet<u128> {
    write(store, move |transaction| async move {
        query(
            transaction,
            "SELECT run_id FROM {prefix}runs WHERE status=$1",
            vec![Parameter::Text(status.into())],
        )
        .await
    })
    .await
    .expect("read the runs")
    .iter()
    .map(|row| run_number(&row["run_id"]))
    .collect()
}

async fn claim_rows(store: &ControlStore, sql: &'static str) -> Vec<(String, u128)> {
    write(store, move |transaction| async move {
        query(transaction, sql, Vec::new()).await
    })
    .await
    .expect("read the write claims")
    .iter()
    .map(|row| {
        (
            row["node_key"].as_str().expect("node").to_owned(),
            run_number(&row["run_id"]),
        )
    })
    .collect()
}

fn run_number(value: &serde_json::Value) -> u128 {
    Uuid::parse_str(value.as_str().expect("run ID"))
        .expect("run ID")
        .as_u128()
}

/// Hold `lease` for a day, so a long test never loses it mid-claim.
pub(crate) async fn hold_lease(store: &ControlStore, lease: SchedulerLease) -> SchedulerLease {
    let expires_at = Utc::now() + TimeDelta::days(1);
    let held = write(store, move |transaction| async move {
        query(
            transaction,
            "UPDATE {prefix}scheduler_lease SET expires_at=$1 WHERE name='scheduler' AND holder=$2 AND epoch=$3 RETURNING holder",
            vec![
                Parameter::Time(expires_at),
                Parameter::Id(lease.holder),
                Parameter::Integer(lease.epoch),
            ],
        )
        .await
    })
    .await
    .expect("hold the lease");
    assert_eq!(held.len(), 1, "the held lease is the current one");
    SchedulerLease {
        expires_at,
        ..lease
    }
}

/// The run log's event types for run number `id`, in the order they were appended.
pub(crate) async fn run_event_types(store: &ControlStore, id: u128) -> Vec<String> {
    write(store, move |transaction| async move {
        query(
            transaction,
            "SELECT event_type FROM {prefix}lifecycle_event_log WHERE run_id=$1 ORDER BY storage_id",
            vec![Parameter::Text(Uuid::from_u128(id).to_string())],
        )
        .await
    })
    .await
    .expect("read the run log")
    .iter()
    .map(|row| row["event_type"].as_str().expect("event type").to_owned())
    .collect()
}

/// Run number `id`'s status and node counts, as its row projects them.
pub(crate) async fn projected_run(store: &ControlStore, id: u128) -> (String, serde_json::Value) {
    let row = write(store, move |transaction| async move {
        query(
            transaction,
            "SELECT status, node_counts_json FROM {prefix}runs WHERE run_id=$1",
            vec![Parameter::Id(Uuid::from_u128(id))],
        )
        .await
    })
    .await
    .expect("read the run")
    .remove(0);
    let counts = row["node_counts_json"].as_str().map_or_else(
        || row["node_counts_json"].clone(),
        |text| serde_json::from_str(text).expect("node counts"),
    );
    (row["status"].as_str().expect("status").to_owned(), counts)
}

/// Run number `id`'s status and the reason it gives.
pub(crate) async fn stored_status(store: &ControlStore, id: u128) -> (String, String) {
    let row = write(store, move |transaction| async move {
        query(
            transaction,
            "SELECT status, status_reason FROM {prefix}runs WHERE run_id=$1",
            vec![Parameter::Id(Uuid::from_u128(id))],
        )
        .await
    })
    .await
    .expect("read the run")
    .remove(0);
    (
        row["status"].as_str().expect("status").to_owned(),
        row["status_reason"].as_str().unwrap_or_default().to_owned(),
    )
}

/// Run number `id`'s node rows as stored, by node, so a test can see that a failed report changed none.
pub(crate) async fn node_rows(store: &ControlStore, id: u128) -> Vec<serde_json::Value> {
    write(store, move |transaction| async move {
        query(
            transaction,
            "SELECT * FROM {prefix}run_nodes WHERE run_id=$1 ORDER BY node_key",
            vec![Parameter::Id(Uuid::from_u128(id))],
        )
        .await
    })
    .await
    .expect("read the run's nodes")
    .into_iter()
    .map(|row| serde_json::to_value(row).expect("node row"))
    .collect()
}

/// Apply one change under `authority`: whether it changed anything.
pub(crate) async fn apply(
    store: &ControlStore,
    authority: RunAuthority<'_>,
    change: &FakeChangeRequest,
) -> Result<bool, dagnet_store::store::errors::ControlError> {
    change_run_batch::<FakeHost>(store, (authority, std::slice::from_ref(change)), None)
        .await
        .map(|applied| applied[0])
}

/// The runs at the location's default target in `listing`, as the run core lists and describes them for its host, with a marker for each row it can't read.
pub(crate) async fn listed_runs(
    store: &ControlStore,
    location_id: Uuid,
    listing: RunsListing,
) -> (Vec<FakeRecord>, Vec<UnreadableRun>) {
    let transaction = begin(store, TransactionMode::Read).await.expect("begin");
    let (transaction, listed) =
        list_runs_in::<FakeHost>(transaction, (location_id, TARGET), listing)
            .await
            .expect("list the runs");
    commit(transaction).await.expect("commit");
    listed
}

/// Run numbers of the readable runs and of the markers, in listing order.
pub(crate) fn run_numbers(
    (runs, unreadable): &(Vec<FakeRecord>, Vec<UnreadableRun>),
) -> (Vec<u128>, Vec<u128>) {
    (
        runs.iter().map(|run| run.run_id.as_u128()).collect(),
        unreadable.iter().map(|run| run.run_id.as_u128()).collect(),
    )
}

/// Replace run number `id`'s stored request with one no release reads, and set its status.
pub(crate) async fn unreadable_request(store: &ControlStore, id: u128, status: &'static str) {
    write(store, move |transaction| async move {
        query(
            transaction,
            "UPDATE {prefix}runs SET request_json='{}', status=$2 WHERE run_id=$1",
            vec![
                Parameter::Id(Uuid::from_u128(id)),
                Parameter::Text(status.into()),
            ],
        )
        .await
    })
    .await
    .expect("store a request no release reads");
}

/// The reason code run number `id`'s terminal event gives.
pub(crate) async fn terminal_reason_code(store: &ControlStore, id: u128) -> Option<RunReasonCode> {
    let rows = write(store, move |transaction| async move {
        query(
            transaction,
            "SELECT payload_json FROM {prefix}lifecycle_event_log WHERE run_id=$1 AND event_type='run_terminated'",
            vec![Parameter::Text(Uuid::from_u128(id).to_string())],
        )
        .await
    })
    .await
    .expect("read the terminal event");
    let payload = rows[0]["payload_json"].as_str().map_or_else(
        || rows[0]["payload_json"].clone(),
        |text| serde_json::from_str(text).expect("JSON payload"),
    );
    serde_json::from_value(payload["change"]["change"]["reason_code"].clone())
        .expect("a reason code or none")
}

/// Queue a copy of run number `id` under a run ID no release reads, first in claim order; only SQLite can store one.
pub(crate) async fn unaddressable_copy(store: &ControlStore, id: u128) {
    let mut transaction = begin(store, TransactionMode::Write).await.expect("begin");
    for (statement, parameters) in [
        (
            "CREATE TEMP TABLE copied AS SELECT * FROM {prefix}runs WHERE run_id=$1",
            vec![Parameter::Id(Uuid::from_u128(id))],
        ),
        (
            "UPDATE copied SET run_id='not-a-run-id', request_json='{}', priority=9",
            vec![],
        ),
        ("INSERT INTO {prefix}runs SELECT * FROM copied", vec![]),
    ] {
        (transaction, _) = query(transaction, statement, parameters)
            .await
            .expect("queue a row under a run ID no release reads");
    }
    commit(transaction).await.expect("commit");
}

/// The run IDs still queued and unclaimed, as stored.
pub(crate) async fn unclaimed_queued(store: &ControlStore) -> Vec<String> {
    write(store, move |transaction| async move {
        query(
            transaction,
            "SELECT run_id FROM {prefix}runs WHERE status='queued' AND worker_instance IS NULL",
            Vec::new(),
        )
        .await
    })
    .await
    .expect("read the queue")
    .iter()
    .map(|row| row["run_id"].as_str().unwrap_or_default().to_owned())
    .collect()
}

/// Whether run number `id` was ever launched.
pub(crate) async fn launched(store: &ControlStore, id: u128) -> bool {
    !write(store, move |transaction| async move {
        query(
            transaction,
            "SELECT launched_at FROM {prefix}runs WHERE run_id=$1",
            vec![Parameter::Id(Uuid::from_u128(id))],
        )
        .await
    })
    .await
    .expect("read the run")[0]["launched_at"]
        .is_null()
}

/// The node waits run number `id`'s log records, by event type, in the order they were appended.
pub(crate) async fn logged_waits(
    store: &ControlStore,
    id: u128,
) -> Vec<(String, serde_json::Value)> {
    write(store, move |transaction| async move {
        query(
            transaction,
            "SELECT event_type, payload_json FROM {prefix}lifecycle_event_log \
             WHERE run_id=$1 AND event_type LIKE 'run_node_waits%' ORDER BY storage_id",
            vec![Parameter::Text(Uuid::from_u128(id).to_string())],
        )
        .await
    })
    .await
    .expect("read the run log")
    .iter()
    .map(|row| {
        let payload = row["payload_json"].as_str().map_or_else(
            || row["payload_json"].clone(),
            |text| serde_json::from_str(text).expect("JSON payload"),
        );
        (
            row["event_type"].as_str().expect("event type").to_owned(),
            payload["waits"].clone(),
        )
    })
    .collect()
}

/// The claim's run process reports one change to its run.
pub(crate) async fn report(store: &ControlStore, claim: &FakeClaim, change: FakeChange) {
    let request = FakeChangeRequest {
        event_id: Uuid::now_v7(),
        run_id: claim.request.run_id,
        claim_id: Some(claim.claim_id()),
        change,
    };
    let run_process = RunAuthority::RunProcess {
        run_id: claim.request.run_id,
        claim_id: claim.claim_id(),
    };
    apply(store, run_process, &request).await.expect("report");
}

/// Node names as the key set a released claim carries.
pub(crate) fn node_keys(nodes: &[&str]) -> BTreeSet<String> {
    nodes.iter().map(|node| (*node).to_owned()).collect()
}

/// The wait on the `orders` node, then its release, as the log records them for a holder named by run number.
pub(crate) fn orders_wait_and_release(holder: Option<u128>) -> Vec<(String, serde_json::Value)> {
    let wait = serde_json::json!([{
        "node_key": "orders",
        "run_id": holder.map(Uuid::from_u128),
    }]);
    [NODE_WAITS_EVENT, NODE_WAITS_CLEARED_EVENT]
        .map(|kind| (kind.to_owned(), wait.clone()))
        .to_vec()
}

/// A job concurrency limit a run takes: its name, the slots the run takes and the job concurrency limit.
pub(crate) type JobConcurrencyLimitTake<'a> = (&'a str, u32, u32);

/// A run a job concurrency limit test queues: its number, its priority and the job concurrency limits it takes.
pub(crate) type RunWithJobConcurrencyLimits<'a> = (u128, i64, &'a [JobConcurrencyLimitTake<'a>]);

/// `requests` queued at `scope`, each its number, priority and job concurrency limits, building a node of its own: the runs the scheduler holding `lease` claims until none is claimable under the server's `caps`, by number in claim order, and the slots held then per job concurrency limit, across locations.
pub(crate) async fn claimed_under_job_concurrency_limits(
    store: &ControlStore,
    (lease, scope): (&SchedulerLease, (Uuid, Uuid)),
    (requests, caps): (&[RunWithJobConcurrencyLimits<'_>], &[(&str, u32)]),
) -> (Vec<u128>, Vec<(String, i64)>) {
    use dagnet_server::declarations::models::JobConcurrencySlots;
    use dagnet_server::runs::main::execution::claim_next_run::claim_next_run;
    use std::num::NonZeroU32;

    let slots = |amount: u32| NonZeroU32::new(amount).expect("positive");
    let queued: Vec<FakeRequest> = requests
        .iter()
        .map(|(id, priority, job_concurrency_limits)| FakeRequest {
            job_concurrency_limits: job_concurrency_limits
                .iter()
                .map(|(job_concurrency_limit, amount, limit)| {
                    (
                        (*job_concurrency_limit).to_owned(),
                        JobConcurrencySlots {
                            amount: slots(*amount),
                            limit: slots(*limit),
                        },
                    )
                })
                .collect(),
            ..fake_request(scope, *id, *priority, &[format!("node_{id}").as_str()])
        })
        .collect();
    queue_fake(store, &queued).await;
    let caps: BTreeMap<String, NonZeroU32> = caps
        .iter()
        .map(|(job_concurrency_limit, cap)| ((*job_concurrency_limit).to_owned(), slots(*cap)))
        .collect();
    let mut claimed = Vec::new();
    for _ in 0..=requests.len() {
        claimed.extend(
            claim_next_run::<FakeHost>(store, lease, &caps, None)
                .await
                .expect("claim")
                .map(|claim| claim.request.run_id.as_u128()),
        );
    }
    let held = write(store, |transaction| async move {
        query(
            transaction,
            "SELECT group_key, COUNT(*) AS held FROM {prefix}concurrency_slots GROUP BY group_key ORDER BY group_key",
            Vec::new(),
        )
        .await
    })
    .await
    .expect("read the slots")
    .iter()
    .map(|row| {
        (
            row["group_key"]
                .as_str()
                .and_then(|key| key.rsplit('/').next())
                .expect("job_concurrency_limit")
                .to_owned(),
            row["held"].as_i64().expect("count"),
        )
    })
    .collect();
    (claimed, held)
}
