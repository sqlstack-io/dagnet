use crate::proxy::groups::{ended, ends, nodes, started};
use crate::proxy::test_types::LiveReportTestCase;
use crate::proxy::test_types::Published;
use crate::store_helpers::{close_test_store, migrate_store, open_test_store, run};
use crate::store_test_types::Backend;
use dagnet_server::sandbox_workers::models::SandboxWorkerScope;
use dagnet_server::sandbox_workers::types::SupervisedTaskProcess;
use dagnet_server::scheduler::models::{
    AssetClaim, AssetScheduler, AssetTaskProcess, SchedulerState,
};
use dagnet_store::store::main::read_records::read_records;
use dagnet_store::store::models::Parameter;
use serde_json::{Value, json};
use std::collections::BTreeSet;
use std::io::Write;
use uuid::Uuid;

/// A fetch step's start and end, then two nodes' starts and finishes.
const STEP_AND_TWO_NODES: [&str; 6] = [
    "step_started",
    "step_finished",
    "node_started",
    "node_finished",
    "node_started",
    "node_finished",
];

#[test]
fn given_a_task_process_reporting_each_node_as_it_goes_when_the_server_polls_then_each_node_starts_and_ends_as_told_and_a_broken_line_fails_the_run()
 {
    let test_cases = [
        LiveReportTestCase {
            description: "SQLite",
            backend: Backend::Sqlite,
            expected_events: STEP_AND_TWO_NODES,
            expected_broken_reason: "Task process report names a node outside the selection",
        },
        LiveReportTestCase {
            description: "PostgreSQL",
            backend: Backend::Postgres,
            expected_events: STEP_AND_TWO_NODES,
            expected_broken_reason: "Task process report names a node outside the selection",
        },
    ];
    for test_case in test_cases {
        run(async {
            let Some(fixture) = open_test_store(test_case.backend).await else {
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
                json!(1),
                "{}",
                test_case.description
            );
            let state = SchedulerState::new(Uuid::now_v7());
            let (state, _) = SchedulerState::scheduler_cycle::<AssetScheduler>(store, state)
                .await
                .expect("schedule");
            let session = (store, state.lease().expect("leader"));
            let scope = SandboxWorkerScope {
                location_id: setup.location_id,
                target: "dev",
                server_url: "http://localhost",
                max_task_processes: std::num::NonZeroUsize::MIN,
                pool_caps: &Default::default(),
            };
            let eligible = BTreeSet::from([(setup.location_id, "dev".to_owned())]);
            AssetTaskProcess::advance(session, scope, &eligible)
                .await
                .expect("advance");
            let claim = AssetClaim::next(session, scope)
                .await
                .expect("claim")
                .expect("a member");
            let run = claim.request.run_id;
            let (mut task_process, mut report) = started(session, claim).await;
            let mut tell = async |task_process: &mut AssetTaskProcess, text: &str| {
                report.write_all(text.as_bytes()).expect("write");
                task_process.report_progress(session).await.expect("poll");
                nodes(store, run).await
            };
            let node = |key: &str, status: &str, started: bool, ended: bool| {
                (key.to_owned(), status.to_owned(), started, ended)
            };

            assert_eq!(
                tell(&mut task_process, "{\"step_started\":\"fetched\"}\n{\"step\":\"fetched\",\"ms\":120}\n{\"started\":\"asset:orders\"}\n").await,
                [
                    node("asset:orders", "running", true, false),
                    node("asset:returns", "pending", false, false)
                ],
                "a start shows at once on {}", test_case.description
            );
            assert_eq!(
                tell(&mut task_process, "{\"finished\":\"asset:orders\",\"status\":\"success\"}\n{\"started\":\"asset:returns\"}\n{\"finished\":\"asset:ret").await,
                [node("asset:orders", "success", true, true), node("asset:returns", "running", true, false)],
                "a finish shows at once, and half a line waits for the rest on {}", test_case.description
            );
            assert_eq!(
                tell(&mut task_process, "urns\",\"status\":\"failed\"}\n{\"asset:orders\":\"success\",\"asset:returns\":\"failed\"}").await,
                [node("asset:orders", "success", true, true), node("asset:returns", "failed", true, true)],
                "the rest of the line finishes the node on {}", test_case.description
            );
            ends(session, &mut task_process, 1).await;
            assert_eq!(
                ended(store, run).await.0,
                "failed",
                "{}",
                test_case.description
            );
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
                test_case.expected_events,
                "each node's start and finish is one event, however often it was read, on {}",
                test_case.description
            );

            // The group's other member checks what the first built; its task process starts the check, then names a node it doesn't build.
            let claim = AssetClaim::next(session, scope)
                .await
                .expect("claim")
                .expect("the check's member");
            let checked = claim.request.run_id;
            let (mut task_process, mut report) = started(session, claim).await;
            report
                .write_all(b"{\"started\":\"check:counted\"}\n{\"started\":\"asset:elsewhere\"}\n{\"finished\":\"check:counted\",\"status\":\"success\"}\n")
                .expect("write");
            task_process.report_progress(session).await.expect("poll");
            assert_eq!(
                nodes(store, checked).await,
                [node("check:counted", "running", true, false)],
                "what came before a broken line is told, and nothing after it on {}",
                test_case.description
            );
            report
                .write_all(b"{\"check:counted\":\"success\"}")
                .expect("write");
            ends(session, &mut task_process, 0).await;
            assert_eq!(
                (ended(store, checked).await, nodes(store, checked).await),
                (
                    (
                        "failed".to_owned(),
                        test_case.expected_broken_reason.to_owned()
                    ),
                    vec![node("check:counted", "failed", true, true)]
                ),
                "the outcomes after a broken line count for nothing, and the started check ends with the run on {}",
                test_case.description
            );
            let cursors: Vec<Value> = read_records(
                store,
                "SELECT (SELECT changed_storage_id FROM dgn_run_nodes WHERE run_id=$1 AND node_key='check:counted') AS node, \
                 (SELECT MAX(storage_id) FROM dgn_lifecycle_event_log WHERE run_id=$2 AND event_type='run_finished') AS finished",
                vec![Parameter::Id(checked), Parameter::Text(checked.to_string())],
            )
            .await
            .expect("cursors");
            assert_eq!(
                cursors[0]["node"], cursors[0]["finished"],
                "a page reading changes since the check started sees it end on {}",
                test_case.description
            );
            close_test_store(fixture).await;
        });
    }
}
