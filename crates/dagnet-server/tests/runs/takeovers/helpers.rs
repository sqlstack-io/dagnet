//! A run that started `orders` and ended one of the ways a run ends, and the takeovers later runs see.

use crate::location_helpers::create_location;
use crate::runs::claims_helpers::{apply, fake_request, published_snapshot, queue_fake, report};
use crate::runs::helpers::TARGET;
use crate::runs::test_types::{FakeChange, FakeChangeRequest, FakeClaim, FakeHost, LostRunEnding};
use chrono::{DateTime, Duration, Utc};
use dagnet_auth::access::main::people::bootstrap_user::bootstrap_user;
use dagnet_auth::credentials::models::AuditContext;
use dagnet_control::scheduler::main::acquire_lease::acquire_lease;
use dagnet_control::scheduler::models::SchedulerLease;
use dagnet_server::lost_runs::models::{ConfirmedFrom, StaleClaimTimeout};
use dagnet_server::runs::constants::{
    DEFAULT_STALE_CLAIM_TIMEOUT_SECONDS, WAREHOUSE_DEADLINE_KEY, WAREHOUSE_USER_KEY,
};
use dagnet_server::runs::main::execution::change_run_batch::change_run_batch;
use dagnet_server::runs::main::execution::claim_next_run::claim_next_run;
use dagnet_server::runs::main::lifecycle::held_takeovers::held_takeovers;
use dagnet_server::runs::models::{NodeOutcome, RunAuthority, RunOutcome, RunReasonCode, Takeover};
use dagnet_server::runs::types::RunChangeKind;
use dagnet_server::sandbox_workers::constants::UNREPORTED_END_KEYS;
use dagnet_store::store::main::query::query;
use dagnet_store::store::main::write::write;
use dagnet_store::store::models::{ControlStore, Parameter};
use std::collections::{BTreeMap, BTreeSet};
use uuid::Uuid;

/// A migrated store with a published snapshot at a new location, the scheduler lease, the location and snapshot, and its administrator.
pub(crate) async fn setup(
    store: &ControlStore,
) -> (SchedulerLease, (Uuid, Uuid), (AuditContext, Uuid)) {
    crate::store_helpers::migrate_store(store)
        .await
        .expect("migrate");
    let context = AuditContext {
        actor: "orders-admin".into(),
        granting_role: "admin".into(),
        request_id: Uuid::now_v7(),
        ip_address: None,
    };
    let administrator = bootstrap_user(store, &context, "orders-admin")
        .await
        .expect("administrator");
    let location = create_location(store, "orders", "orders-admin")
        .await
        .expect("location");
    let snapshot = published_snapshot(store, (location, TARGET)).await;
    let lease = acquire_lease(store, (Uuid::now_v7(), None))
        .await
        .expect("elect")
        .expect("leader");
    (lease, (location, snapshot), (context, administrator))
}

/// Queue run number `id` over `nodes`, claim it, and its task process reports it started.
pub(crate) async fn start_run(
    store: &ControlStore,
    lease: &SchedulerLease,
    (scope, id, nodes): ((Uuid, Uuid), u128, &[&str]),
) -> FakeClaim {
    queue_fake(store, &[fake_request(scope, id, 0, nodes)]).await;
    let claim = claim_next_run::<FakeHost>(store, lease, &BTreeMap::new(), None)
        .await
        .expect("claim")
        .expect("the run starts");
    assert_eq!(claim.request.run_id, Uuid::from_u128(id), "the run claimed");
    report(store, &claim, FakeChange::Started).await;
    claim
}

/// The run's task process connects as `ETL`, sends two statements untagged and starts `orders`.
pub(crate) async fn started_orders(store: &ControlStore, claim: &FakeClaim) {
    let task_process = |key: &str, change: FakeChange| FakeChangeRequest {
        event_id: Uuid::new_v5(&claim.claim_id, key.as_bytes()),
        run_id: claim.request.run_id,
        claim_id: Some(claim.claim_id),
        change,
    };
    let changes = [
        task_process(
            WAREHOUSE_USER_KEY,
            FakeChange::WarehouseUser { user: "ETL".into() },
        ),
        task_process(
            "untagged-statements/1",
            FakeChange::UntaggedStatements { count: 1 },
        ),
        task_process(
            "untagged-statements/2",
            FakeChange::UntaggedStatements { count: 2 },
        ),
        task_process(
            "node-started/orders",
            FakeChange::NodeStarted {
                node_key: "orders".into(),
            },
        ),
    ];
    change_run_batch::<FakeHost>(
        store,
        (
            RunAuthority::TaskProcess {
                run_id: claim.request.run_id,
                claim_id: claim.claim_id,
            },
            &changes,
        ),
        None,
    )
    .await
    .expect("task process facts");
}

/// End the run as `ending` does, while `orders` is still running.
pub(crate) async fn end(
    store: &ControlStore,
    (lease, claim): (&SchedulerLease, &FakeClaim),
    ending: LostRunEnding,
) {
    let (reported, recorded) = ending(claim);
    for change in reported {
        report(store, claim, change).await;
    }
    for (key, change) in recorded {
        let request = FakeChangeRequest {
            event_id: Uuid::new_v5(&claim.claim_id, key.as_bytes()),
            run_id: claim.request.run_id,
            claim_id: Some(claim.claim_id),
            change,
        };
        apply(store, RunAuthority::Scheduler(lease), &request)
            .await
            .expect("scheduler ends the run");
    }
}

fn cancelled() -> FakeChange {
    FakeChange::Finished {
        outcome: RunOutcome::Cancelled,
        reason: "cancelled".into(),
        reason_code: Some(RunReasonCode::Cancelled),
        exit_code: None,
    }
}

fn node_finished(node: &str, outcome: NodeOutcome, error_code: Option<&str>) -> FakeChange {
    FakeChange::NodeFinished {
        node_key: node.into(),
        outcome,
        error_message: None,
        phase: None,
        skipped_because_of: None,
        error_code: error_code.map(str::to_owned),
    }
}

/// Its task process vanished; the scheduler failed its running nodes as lost and ended it.
pub(crate) fn lost_task_process(
    claim: &FakeClaim,
) -> (Vec<FakeChange>, Vec<(&'static str, FakeChange)>) {
    let lost = FakeChange::TaskProcessLost {
        task_process_id: claim.claim_id,
        exit_code: Some(137),
    };
    let failed = FakeChange::Finished {
        outcome: RunOutcome::Failed,
        reason: "task process lost".into(),
        reason_code: Some(RunReasonCode::TaskProcessLost),
        exit_code: Some(137),
    };
    (
        Vec::new(),
        vec![("worker-lost", lost), (UNREPORTED_END_KEYS[0], failed)],
    )
}

/// Its task process vanished while `orders` ran its cancel callbacks; the scheduler failed it as lost and ended the run.
pub(crate) fn lost_while_stopping(
    claim: &FakeClaim,
) -> (Vec<FakeChange>, Vec<(&'static str, FakeChange)>) {
    let stopping = FakeChange::NodeStopping {
        node_key: "orders".into(),
        grace_seconds: 60,
    };
    (vec![stopping], lost_task_process(claim).1)
}

/// Its cancelled task process was killed for not stopping; the scheduler ended it cancelled.
pub(crate) fn killed_after_cancel(
    _: &FakeClaim,
) -> (Vec<FakeChange>, Vec<(&'static str, FakeChange)>) {
    (Vec::new(), vec![(UNREPORTED_END_KEYS[0], cancelled())])
}

/// Its cancelled task process reported `orders` cancelled while it may still have been running, then was killed.
pub(crate) fn abandoned_then_killed(
    _: &FakeClaim,
) -> (Vec<FakeChange>, Vec<(&'static str, FakeChange)>) {
    let abandoned = node_finished("orders", NodeOutcome::Cancelled, None);
    (vec![abandoned], vec![(UNREPORTED_END_KEYS[1], cancelled())])
}

/// Its task process stopped its statements and reported the run cancelled itself.
pub(crate) fn task_process_cancelled(
    _: &FakeClaim,
) -> (Vec<FakeChange>, Vec<(&'static str, FakeChange)>) {
    (vec![cancelled()], Vec::new())
}

/// The takeover of `orders` from `lost`, by `owner`'s warehouse user and untagged statements, clearing the default stale claim timeout after `lost` ended; none without an owner.
pub(crate) async fn expected(
    store: &ControlStore,
    lost: &FakeClaim,
    owner: Option<(&str, u32)>,
) -> Vec<Takeover> {
    let Some((user, untagged)) = owner else {
        return Vec::new();
    };
    vec![Takeover {
        run_id: lost.request.run_id,
        node_keys: BTreeSet::from(["orders".to_owned()]),
        warehouse_user: Some(user.to_owned()),
        untagged_statements: untagged,
        clears_at: ended_at(store, lost.request.run_id).await
            + Duration::seconds(DEFAULT_STALE_CLAIM_TIMEOUT_SECONDS),
    }]
}

/// The takeovers `claim`'s run must stop before writing the nodes it holds and isn't waiting for, under `limit`.
pub(crate) async fn held(
    store: &ControlStore,
    claim: &FakeClaim,
    limit: StaleClaimTimeout,
) -> Vec<Takeover> {
    let request = claim.request.clone();
    write(store, move |transaction| async move {
        held_takeovers::<FakeChange>(transaction, (&request, limit), &BTreeSet::new()).await
    })
    .await
    .expect("held takeovers")
}

/// When the scheduler ended `run`.
pub(crate) async fn ended_at(store: &ControlStore, run: Uuid) -> DateTime<Utc> {
    let rows = write(store, move |transaction| async move {
        query(
            transaction,
            "SELECT ended_at FROM {prefix}runs WHERE run_id=$1",
            vec![Parameter::Id(run)],
        )
        .await
    })
    .await
    .expect("ended_at");
    serde_json::from_value(rows[0]["ended_at"].clone()).expect("ended")
}

/// The code `run` failed `orders` with, if any.
pub(crate) async fn orders_error_code(store: &ControlStore, run: Uuid) -> Option<String> {
    let rows = write(store, move |transaction| async move {
        query(
            transaction,
            "SELECT error_code FROM {prefix}run_nodes WHERE run_id=$1 AND kind='node' AND node_key='orders'",
            vec![Parameter::Id(run)],
        )
        .await
    })
    .await
    .expect("orders row");
    rows[0]["error_code"].as_str().map(str::to_owned)
}

/// Another run, number 2, builds each of `rebuilt` cleanly, after the first run ended.
pub(crate) async fn rebuild(
    store: &ControlStore,
    (lease, scope): (&SchedulerLease, (Uuid, Uuid)),
    rebuilt: &[&str],
) {
    for node in rebuilt {
        let rebuild = start_run(store, lease, (scope, 2, &[node])).await;
        for change in [
            FakeChange::NodeStarted {
                node_key: (*node).into(),
            },
            node_finished(node, NodeOutcome::Success, None),
            FakeChange::Finished {
                outcome: RunOutcome::Success,
                reason: String::new(),
                reason_code: None,
                exit_code: Some(0),
            },
        ] {
            report(store, &rebuild, change).await;
        }
    }
}

/// Run number 4, which fails `orders` with `R015`, as a task process does when the lost run that started it can't be confirmed stopped, and ends.
pub(crate) async fn failed_for_lost_run(
    store: &ControlStore,
    (lease, scope): (&SchedulerLease, (Uuid, Uuid)),
) -> FakeClaim {
    let blocked = start_run(store, lease, (scope, 4, &["orders"])).await;
    for change in [
        node_finished("orders", NodeOutcome::Failed, Some("R015")),
        FakeChange::Finished {
            outcome: RunOutcome::Failed,
            reason: "orders wasn't written".into(),
            reason_code: Some(RunReasonCode::RunRefused),
            exit_code: Some(1),
        },
    ] {
        report(store, &blocked, change).await;
    }
    blocked
}

/// The run's task process reports that its warehouse stops every statement it sends at `at`; with no `at`, it reports nothing.
pub(crate) async fn warehouse_deadline(
    store: &ControlStore,
    claim: &FakeClaim,
    at: Option<DateTime<Utc>>,
) {
    let reported: Vec<FakeChangeRequest> = at
        .map(|at| FakeChangeRequest {
            event_id: Uuid::new_v5(&claim.claim_id, WAREHOUSE_DEADLINE_KEY.as_bytes()),
            run_id: claim.request.run_id,
            claim_id: Some(claim.claim_id),
            change: FakeChange::WarehouseDeadline { at },
        })
        .into_iter()
        .collect();
    change_run_batch::<FakeHost>(
        store,
        (
            RunAuthority::TaskProcess {
                run_id: claim.request.run_id,
                claim_id: claim.claim_id,
            },
            &reported,
        ),
        None,
    )
    .await
    .expect("warehouse deadline");
}

/// Who confirmed `run`'s statements stopped, from where, and the nodes it cleared, read from the run's log; none when nobody did.
pub(crate) async fn confirmation(
    store: &ControlStore,
    run: Uuid,
) -> Option<(String, ConfirmedFrom, BTreeSet<String>)> {
    let rows = write(store, move |transaction| async move {
        query(
            transaction,
            "SELECT payload_json FROM {prefix}lifecycle_event_log \
             WHERE run_id=$1 AND event_type='run_statements_confirmed_stopped'",
            vec![Parameter::Text(run.to_string())],
        )
        .await
    })
    .await
    .expect("confirmation");
    let stored = rows.first()?["payload_json"].clone();
    let payload: serde_json::Value = stored.as_str().map_or_else(
        || stored.clone(),
        |text| serde_json::from_str(text).expect("JSON payload"),
    );
    let Some(FakeChange::StatementsConfirmedStopped {
        actor,
        from,
        node_keys,
    }) = FakeChange::stored(&payload).expect("stored")
    else {
        return None;
    };
    Some((actor, from, node_keys))
}
