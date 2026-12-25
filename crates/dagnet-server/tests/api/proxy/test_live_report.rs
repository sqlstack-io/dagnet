use crate::proxy::groups::Published;
use crate::store_helpers::{close_test_store, migrate_store, open_test_store, run};
use crate::store_test_types::Backend;
use dagnet_cli::workers::models::WorkerExit;
use dagnet_control::scheduler::models::SchedulerLease;
use dagnet_server::launchers::models::LauncherScope;
use dagnet_server::launchers::types::SupervisedWorker;
use dagnet_server::runs::main::liveness::observe_run::observe_run;
use dagnet_server::scheduler::models::{
    AssetChangeRequest, AssetClaim, AssetScheduler, AssetWorker, SchedulerState,
};
use dagnet_store::store::main::read_records::read_records;
use dagnet_store::store::models::{ControlStore, Parameter};
use serde_json::{Value, json};
use std::collections::BTreeSet;
use std::io::Write;
use uuid::Uuid;

/// Each node of `run` as `(key, status, started, ended)`, by key.
async fn nodes(store: &ControlStore, run: Uuid) -> Vec<(String, String, bool, bool)> {
    let rows: Vec<Value> = read_records(
        store,
        "SELECT node_key, status, started_at, ended_at FROM dgn_run_nodes WHERE run_id=$1 ORDER BY node_key",
        vec![Parameter::Id(run)],
    )
    .await
    .expect("nodes");
    rows.iter()
        .map(|row| {
            (
                row["node_key"].as_str().unwrap_or_default().to_owned(),
                row["status"].as_str().unwrap_or_default().to_owned(),
                !row["started_at"].is_null(),
                !row["ended_at"].is_null(),
            )
        })
        .collect()
}

/// The run's status and why it ended.
async fn ended(store: &ControlStore, run: Uuid) -> (String, String) {
    let rows: Vec<Value> = read_records(
        store,
        "SELECT status, status_reason FROM dgn_runs WHERE run_id=$1",
        vec![Parameter::Id(run)],
    )
    .await
    .expect("run");
    (
        rows[0]["status"].as_str().unwrap_or_default().to_owned(),
        rows[0]["status_reason"]
            .as_str()
            .unwrap_or_default()
            .to_owned(),
    )
}

/// Starts `claim`'s run with a worker whose report the test writes.
async fn started(
    session: (&ControlStore, &SchedulerLease),
    claim: AssetClaim,
) -> (AssetWorker, std::fs::File) {
    let report = tempfile::tempfile().expect("report");
    claim
        .progress(session, None, "", &Default::default())
        .await
        .expect("start the run");
    (
        AssetWorker::with_report(claim, report.try_clone().expect("report")),
        report,
    )
}

async fn ends(session: (&ControlStore, &SchedulerLease), worker: &mut AssetWorker, code: i64) {
    worker.record_exit(Some(WorkerExit::Code(code)));
    let state = observe_run::<AssetChangeRequest>(session.0, worker.claim().request.run_id)
        .await
        .expect("observe");
    worker
        .report_end(session, &state, "the worker exited")
        .await
        .expect("end the run");
}

#[test]
fn given_a_worker_reporting_each_node_as_it_goes_when_the_server_polls_then_each_node_starts_and_ends_as_told_and_a_broken_line_fails_the_run()
 {
    for backend in [Backend::Sqlite, Backend::Postgres] {
        run(async {
            let Some(fixture) = open_test_store(backend).await else {
                return;
            };
            let store = &fixture.store;
            migrate_store(store).await.expect("migrate");
            let setup = Published::new(store).await;
            assert_eq!(
                setup
                    .publish(
                        &json!({"description":"Nightly","jobs":["orders_only_job","counted_job"]})
                    )
                    .await,
                json!(1)
            );
            let state = SchedulerState::new(Uuid::now_v7());
            let (state, _) = SchedulerState::scheduler_cycle::<AssetScheduler>(store, state)
                .await
                .expect("schedule");
            let session = (store, state.lease().expect("leader"));
            let scope = LauncherScope {
                location_id: setup.location_id,
                target: "dev",
                server_url: "http://localhost",
                max_workers: std::num::NonZeroUsize::MIN,
                pool_caps: &Default::default(),
            };
            let eligible = BTreeSet::from([(setup.location_id, "dev".to_owned())]);
            AssetWorker::advance(session, scope, &eligible)
                .await
                .expect("advance");
            let claim = AssetClaim::next(session, scope)
                .await
                .expect("claim")
                .expect("a member");
            let run = claim.request.run_id;
            let (mut worker, mut report) = started(session, claim).await;
            let mut tell = async |worker: &mut AssetWorker, text: &str| {
                report.write_all(text.as_bytes()).expect("write");
                worker.report_progress(session).await.expect("poll");
                nodes(store, run).await
            };
            let node = |key: &str, status: &str, started: bool, ended: bool| {
                (key.to_owned(), status.to_owned(), started, ended)
            };

            assert_eq!(
                tell(&mut worker, "{\"step_started\":\"fetched\"}\n{\"step\":\"fetched\",\"ms\":120}\n{\"started\":\"asset:orders\"}\n").await,
                [
                    node("asset:orders", "running", true, false),
                    node("asset:returns", "pending", false, false)
                ],
                "a start shows at once on {backend:?}"
            );
            assert_eq!(
                tell(&mut worker, "{\"finished\":\"asset:orders\",\"status\":\"success\"}\n{\"started\":\"asset:returns\"}\n{\"finished\":\"asset:ret").await,
                [node("asset:orders", "success", true, true), node("asset:returns", "running", true, false)],
                "a finish shows at once, and half a line waits for the rest on {backend:?}"
            );
            assert_eq!(
                tell(&mut worker, "urns\",\"status\":\"failed\"}\n{\"asset:orders\":\"success\",\"asset:returns\":\"failed\"}").await,
                [node("asset:orders", "success", true, true), node("asset:returns", "failed", true, true)],
                "the rest of the line finishes the node on {backend:?}"
            );
            ends(session, &mut worker, 1).await;
            assert_eq!(ended(store, run).await.0, "failed", "on {backend:?}");
            let events: Vec<Value> = read_records(
                store,
                "SELECT event_type FROM dgn_lifecycle_event_log WHERE run_id=$1 AND event_type IN ('step_started','step_finished','node_started','node_finished') ORDER BY storage_id",
                vec![Parameter::Text(run.to_string())],
            )
            .await
            .expect("events");
            assert_eq!(
                events
                    .iter()
                    .map(|e| e["event_type"].as_str().unwrap_or_default())
                    .collect::<Vec<_>>(),
                [
                    "step_started",
                    "step_finished",
                    "node_started",
                    "node_finished",
                    "node_started",
                    "node_finished"
                ],
                "each node's start and finish is one event, however often it was read, on {backend:?}"
            );

            // The group's other member checks what the first built; its worker starts the check, then names a node it doesn't build.
            let claim = AssetClaim::next(session, scope)
                .await
                .expect("claim")
                .expect("the check's member");
            let checked = claim.request.run_id;
            let (mut worker, mut report) = started(session, claim).await;
            report
                .write_all(b"{\"started\":\"check:counted\"}\n{\"started\":\"asset:elsewhere\"}\n{\"finished\":\"check:counted\",\"status\":\"success\"}\n")
                .expect("write");
            worker.report_progress(session).await.expect("poll");
            assert_eq!(
                nodes(store, checked).await,
                [node("check:counted", "running", true, false)],
                "what came before a broken line is told, and nothing after it on {backend:?}"
            );
            report
                .write_all(b"{\"check:counted\":\"success\"}")
                .expect("write");
            ends(session, &mut worker, 0).await;
            assert_eq!(
                (ended(store, checked).await, nodes(store, checked).await),
                (
                    (
                        "failed".to_owned(),
                        "Worker report names a node outside the selection".to_owned()
                    ),
                    vec![node("check:counted", "failed", true, true)]
                ),
                "the outcomes after a broken line count for nothing, and the started check ends with the run on {backend:?}"
            );
            close_test_store(fixture).await;
        });
    }
}
