//! A job group ends storing each node as its members left it, and refuses to end over a group node something else already ended.

use crate::runs::groups_helpers::{
    end_cancelling, end_reporting, end_with_a_finished_group_node, member_finished, node_finished,
    summary, wide_node,
};
use crate::runs::test_types::{
    FakeChange, FinishedGroupNodeTestCase, GroupCancelTestCase, GroupFinishRowsTestCase,
};
use crate::store_helpers::{close_test_store, open_test_store, run};
use crate::store_test_types::Backend;
use dagnet_server::groups::models::RunStatus;
use dagnet_server::runs::models::{NodeOutcome, RunOutcome};

#[test]
fn given_a_member_that_ended_every_kind_of_node_when_the_group_ends_then_its_nodes_and_counts_are_the_members()
 {
    let reports = || {
        vec![
            FakeChange::Started,
            node_finished(&wide_node(0), NodeOutcome::Success),
            FakeChange::NodeFinished {
                node_key: wide_node(1),
                outcome: NodeOutcome::Failed,
                error_message: Some("relation orders_raw is missing".into()),
                phase: Some("post_hook".into()),
                skipped_because_of: None,
                error_code: Some("42S02".into()),
            },
            FakeChange::NodeFinished {
                node_key: wide_node(2),
                outcome: NodeOutcome::Skipped,
                error_message: None,
                phase: None,
                skipped_because_of: Some(wide_node(1)),
                error_code: None,
            },
            node_finished(&wide_node(3), NodeOutcome::Warn),
            member_finished(RunOutcome::Failed),
        ]
    };
    let expected = || {
        summary(
            RunStatus::Failed,
            ["success", "failed", "skipped", "warn"],
            (Some("relation orders_raw is missing"), Some("post_hook")),
        )
    };
    let test_cases = [
        GroupFinishRowsTestCase {
            description: "SQLite",
            backend: Backend::Sqlite,
            reports: reports(),
            expected_summary: expected(),
        },
        GroupFinishRowsTestCase {
            description: "PostgreSQL",
            backend: Backend::Postgres,
            reports: reports(),
            expected_summary: expected(),
        },
    ];
    for test_case in test_cases {
        run(async {
            let Some(fixture) = open_test_store(test_case.backend).await else {
                return;
            };
            let ended = end_reporting(&fixture.store, test_case.reports).await;
            assert_eq!(
                ended, test_case.expected_summary,
                "{}",
                test_case.description
            );
            close_test_store(fixture).await;
        });
    }
}

#[test]
fn given_a_group_cancelled_while_a_member_runs_when_it_ends_then_its_nodes_and_counts_are_the_members()
 {
    let reports = || {
        vec![
            FakeChange::Started,
            node_finished(&wide_node(0), NodeOutcome::Success),
            FakeChange::NodeStarted {
                node_key: wide_node(1),
            },
        ]
    };
    let expected = || {
        summary(
            RunStatus::Cancelled,
            ["success", "cancelled", "cancelled", "cancelled"],
            (None, None),
        )
    };
    let test_cases = [
        GroupCancelTestCase {
            description: "SQLite",
            backend: Backend::Sqlite,
            reports: reports(),
            expected_summary: expected(),
            expected_member_asked: true,
        },
        GroupCancelTestCase {
            description: "PostgreSQL",
            backend: Backend::Postgres,
            reports: reports(),
            expected_summary: expected(),
            expected_member_asked: true,
        },
    ];
    for test_case in test_cases {
        run(async {
            let Some(fixture) = open_test_store(test_case.backend).await else {
                return;
            };
            let (ended, asked) = end_cancelling(&fixture.store, test_case.reports).await;
            assert_eq!(
                (asked, ended),
                (test_case.expected_member_asked, test_case.expected_summary),
                "{}: the cancelled group asks its running member to cancel, then ends as its members left it",
                test_case.description
            );
            close_test_store(fixture).await;
        });
    }
}

#[test]
fn given_a_group_node_that_already_ended_when_the_scheduler_ends_the_group_then_it_refuses_and_changes_nothing()
 {
    let expected_statuses = || {
        [
            ("seed", "pending"),
            ("wide_0000", "pending"),
            ("wide_0001", "pending"),
            ("wide_0002", "success"),
            ("wide_0003", "pending"),
        ]
        .map(|(node, status)| (node.to_owned(), status.to_owned()))
        .to_vec()
    };
    let expected_refusal =
        "invalid control-plane data: node change is inconsistent with its current outcome";
    let test_cases = [
        FinishedGroupNodeTestCase {
            description: "SQLite",
            backend: Backend::Sqlite,
            expected_refusal,
            expected_group: "running",
            expected_statuses: expected_statuses(),
        },
        FinishedGroupNodeTestCase {
            description: "PostgreSQL",
            backend: Backend::Postgres,
            expected_refusal,
            expected_group: "running",
            expected_statuses: expected_statuses(),
        },
    ];
    for test_case in test_cases {
        run(async {
            let Some(fixture) = open_test_store(test_case.backend).await else {
                return;
            };
            let ended = end_with_a_finished_group_node(&fixture.store).await;
            assert_eq!(
                ended,
                (
                    test_case.expected_refusal.to_owned(),
                    test_case.expected_group.to_owned(),
                    test_case.expected_statuses
                ),
                "{}",
                test_case.description
            );
            close_test_store(fixture).await;
        });
    }
}
