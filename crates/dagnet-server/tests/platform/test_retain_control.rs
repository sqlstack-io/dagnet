use crate::platform::helpers::{remaining, seed};
use crate::platform::test_types::{RetainedTestCase, SeededEvent, SeededRun};
use crate::store_helpers::{close_test_store, migrate_store, open_test_store, run};
use crate::store_test_types::Backend;
use dagnet_server::platform::main::maintenance::retain_control::retain_control;
use dagnet_server::platform::models::ControlRetention;

const RUNS: [SeededRun; 13] = [
    SeededRun {
        label: "expired",
        ended_days_ago: Some(100),
        parent: None,
        rerun_of: None,
        output_stored: false,
        finished_storage_id: None,
    },
    SeededRun {
        label: "expired_group",
        ended_days_ago: Some(100),
        parent: None,
        rerun_of: None,
        output_stored: false,
        finished_storage_id: None,
    },
    SeededRun {
        label: "expired_member",
        ended_days_ago: Some(100),
        parent: Some("expired_group"),
        rerun_of: None,
        output_stored: false,
        finished_storage_id: None,
    },
    SeededRun {
        label: "retried",
        ended_days_ago: Some(100),
        parent: None,
        rerun_of: None,
        output_stored: false,
        finished_storage_id: None,
    },
    SeededRun {
        label: "retry",
        ended_days_ago: Some(1),
        parent: None,
        rerun_of: Some("retried"),
        output_stored: false,
        finished_storage_id: None,
    },
    SeededRun {
        label: "kept_group",
        ended_days_ago: Some(100),
        parent: None,
        rerun_of: None,
        output_stored: false,
        finished_storage_id: None,
    },
    SeededRun {
        label: "recent_member",
        ended_days_ago: Some(1),
        parent: Some("kept_group"),
        rerun_of: None,
        output_stored: false,
        finished_storage_id: None,
    },
    SeededRun {
        label: "output_stored",
        ended_days_ago: Some(100),
        parent: None,
        rerun_of: None,
        output_stored: true,
        finished_storage_id: None,
    },
    SeededRun {
        label: "unfinished",
        ended_days_ago: None,
        parent: None,
        rerun_of: None,
        output_stored: false,
        finished_storage_id: None,
    },
    SeededRun {
        label: "running_group",
        ended_days_ago: None,
        parent: None,
        rerun_of: None,
        output_stored: false,
        finished_storage_id: None,
    },
    SeededRun {
        label: "member_of_running_group",
        ended_days_ago: Some(100),
        parent: Some("running_group"),
        rerun_of: None,
        output_stored: false,
        finished_storage_id: None,
    },
    SeededRun {
        label: "older_outcome",
        ended_days_ago: Some(100),
        parent: None,
        rerun_of: None,
        output_stored: false,
        finished_storage_id: Some(1),
    },
    SeededRun {
        label: "newest_outcome",
        ended_days_ago: Some(100),
        parent: None,
        rerun_of: None,
        output_stored: false,
        finished_storage_id: Some(2),
    },
];

const EVENTS: [SeededEvent; 5] = [
    SeededEvent {
        label: "expired_run_event",
        days_ago: 100,
        producer: "scheduler",
        run: Some("expired"),
    },
    SeededEvent {
        label: "retried_run_event",
        days_ago: 100,
        producer: "scheduler",
        run: Some("retried"),
    },
    SeededEvent {
        label: "old_sensor_event",
        days_ago: 40,
        producer: "scheduler",
        run: None,
    },
    SeededEvent {
        label: "recent_sensor_event",
        days_ago: 1,
        producer: "scheduler",
        run: None,
    },
    SeededEvent {
        label: "old_platform_event",
        days_ago: 40,
        producer: "platform",
        run: None,
    },
];

#[test]
fn given_finished_runs_and_scheduler_events_past_retention_when_control_retention_runs_then_only_what_no_kept_run_needs_goes()
 {
    let test_cases = [
        RetainedTestCase {
            description: "an expired run goes with its nodes and node logs",
            label: "expired",
            expected_kept: false,
        },
        RetainedTestCase {
            description: "an expired group goes once its expired member has gone",
            label: "expired_group",
            expected_kept: false,
        },
        RetainedTestCase {
            description: "an expired member of an expired group goes",
            label: "expired_member",
            expected_kept: false,
        },
        RetainedTestCase {
            description: "an expired run a kept run retried stays",
            label: "retried",
            expected_kept: true,
        },
        RetainedTestCase {
            description: "a recent retry stays",
            label: "retry",
            expected_kept: true,
        },
        RetainedTestCase {
            description: "an expired group with a recent member stays",
            label: "kept_group",
            expected_kept: true,
        },
        RetainedTestCase {
            description: "a recent member stays",
            label: "recent_member",
            expected_kept: true,
        },
        RetainedTestCase {
            description: "an expired run whose output is still stored waits for output retention",
            label: "output_stored",
            expected_kept: true,
        },
        RetainedTestCase {
            description: "an unfinished run stays however old",
            label: "unfinished",
            expected_kept: true,
        },
        RetainedTestCase {
            description: "an expired member of a group still running stays",
            label: "member_of_running_group",
            expected_kept: true,
        },
        RetainedTestCase {
            description: "an expired run whose node outcome a later run replaced goes",
            label: "older_outcome",
            expected_kept: false,
        },
        RetainedTestCase {
            description: "an expired run holding a node's newest outcome on its target stays",
            label: "newest_outcome",
            expected_kept: true,
        },
        RetainedTestCase {
            description: "a deleted run's scheduler event goes with it",
            label: "expired_run_event",
            expected_kept: false,
        },
        RetainedTestCase {
            description: "a kept run's old scheduler event stays",
            label: "retried_run_event",
            expected_kept: true,
        },
        RetainedTestCase {
            description: "an old scheduler event that names no run goes",
            label: "old_sensor_event",
            expected_kept: false,
        },
        RetainedTestCase {
            description: "a recent scheduler event stays",
            label: "recent_sensor_event",
            expected_kept: true,
        },
        RetainedTestCase {
            description: "another producer's old event stays",
            label: "old_platform_event",
            expected_kept: true,
        },
    ];
    let retention = ControlRetention {
        run_summary_days: 90,
        scheduler_event_days: 30,
        heartbeat_days: 2,
    };
    for backend in [Backend::Sqlite, Backend::Postgres] {
        run(async {
            let Some(test_store) = open_test_store(backend).await else {
                return;
            };
            let store = &test_store.store;
            migrate_store(store).await.expect("migrate");
            let ids = seed(store, &RUNS, &EVENTS).await;
            let deleted = retain_control(store, retention, &[]).await.expect("retain");
            let repeated = retain_control(store, retention, &[])
                .await
                .expect("retain again");
            let [runs, nodes, node_logs, events] = remaining(store).await;
            assert_eq!(
                (deleted, repeated),
                (4, 0),
                "runs deleted, then none on a repeat, on {backend:?}"
            );
            assert_eq!(
                (&nodes, &node_logs),
                (&runs, &runs),
                "nodes and node logs remain exactly for kept runs on {backend:?}"
            );
            for test_case in &test_cases {
                let id = &ids[test_case.label];
                assert_eq!(
                    runs.contains(id) || events.contains(id),
                    test_case.expected_kept,
                    "{} on {backend:?}",
                    test_case.description
                );
            }
            close_test_store(test_store).await;
        });
    }
}
