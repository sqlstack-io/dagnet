//! A person retries one member of a group run: the scope decides which of its nodes the next attempt builds, a running attempt is stopped, a waiting automatic retry is replaced, and requests the group can't honour are refused without a new attempt.

use crate::runs::groups_helpers::{
    refused_member_retries, replace_a_waiting_retry, retry_a_running_member, retry_with_scope,
};
use crate::runs::test_types::{
    MemberRetryRefusalTestCase, MemberRetryScopeTestCase, ReplacedMemberRetryTestCase,
    RunningMemberRetryTestCase, RunningRetryOutcome,
};
use crate::store_helpers::{close_test_store, open_test_store, run};
use crate::store_test_types::Backend;
use dagnet_server::runs::models::{NodeOutcome, RetryMemberScope};

#[test]
fn given_a_failed_member_when_a_person_retries_it_then_the_scope_decides_its_nodes() {
    let test_cases = [
        MemberRetryScopeTestCase {
            description: "SQLite: unfinished nodes",
            backend: Backend::Sqlite,
            scope: RetryMemberScope::UnfinishedNodes,
            outcomes: (NodeOutcome::Failed, NodeOutcome::Success),
            expected_selection: &["customers", "inventory"],
        },
        MemberRetryScopeTestCase {
            description: "SQLite: whole job",
            backend: Backend::Sqlite,
            scope: RetryMemberScope::WholeJob,
            outcomes: (NodeOutcome::Failed, NodeOutcome::Success),
            expected_selection: &["customers", "inventory", "products"],
        },
        MemberRetryScopeTestCase {
            description: "SQLite: unfinished nodes after a self-skip",
            backend: Backend::Sqlite,
            scope: RetryMemberScope::UnfinishedNodes,
            outcomes: (NodeOutcome::Skipped, NodeOutcome::Failed),
            expected_selection: &["products"],
        },
        MemberRetryScopeTestCase {
            description: "SQLite: whole job after a self-skip",
            backend: Backend::Sqlite,
            scope: RetryMemberScope::WholeJob,
            outcomes: (NodeOutcome::Skipped, NodeOutcome::Failed),
            expected_selection: &["customers", "inventory", "products"],
        },
        MemberRetryScopeTestCase {
            description: "SQLite: unfinished nodes after a stop before a node ran",
            backend: Backend::Sqlite,
            scope: RetryMemberScope::UnfinishedNodes,
            outcomes: (NodeOutcome::NotRun, NodeOutcome::Failed),
            expected_selection: &["customers", "inventory", "products"],
        },
        MemberRetryScopeTestCase {
            description: "PostgreSQL: unfinished nodes",
            backend: Backend::Postgres,
            scope: RetryMemberScope::UnfinishedNodes,
            outcomes: (NodeOutcome::Failed, NodeOutcome::Success),
            expected_selection: &["customers", "inventory"],
        },
        MemberRetryScopeTestCase {
            description: "PostgreSQL: whole job",
            backend: Backend::Postgres,
            scope: RetryMemberScope::WholeJob,
            outcomes: (NodeOutcome::Failed, NodeOutcome::Success),
            expected_selection: &["customers", "inventory", "products"],
        },
        MemberRetryScopeTestCase {
            description: "PostgreSQL: unfinished nodes after a self-skip",
            backend: Backend::Postgres,
            scope: RetryMemberScope::UnfinishedNodes,
            outcomes: (NodeOutcome::Skipped, NodeOutcome::Failed),
            expected_selection: &["products"],
        },
        MemberRetryScopeTestCase {
            description: "PostgreSQL: whole job after a self-skip",
            backend: Backend::Postgres,
            scope: RetryMemberScope::WholeJob,
            outcomes: (NodeOutcome::Skipped, NodeOutcome::Failed),
            expected_selection: &["customers", "inventory", "products"],
        },
        MemberRetryScopeTestCase {
            description: "PostgreSQL: unfinished nodes after a stop before a node ran",
            backend: Backend::Postgres,
            scope: RetryMemberScope::UnfinishedNodes,
            outcomes: (NodeOutcome::NotRun, NodeOutcome::Failed),
            expected_selection: &["customers", "inventory", "products"],
        },
    ];
    for test_case in test_cases {
        run(async {
            let Some(fixture) = open_test_store(test_case.backend).await else {
                return;
            };
            let (retry, (claimed, attempt, selection)) =
                retry_with_scope(&fixture.store, (test_case.outcomes, test_case.scope)).await;
            assert_eq!(
                (claimed, attempt, selection),
                (
                    retry,
                    Some(2),
                    test_case
                        .expected_selection
                        .iter()
                        .map(|node| (*node).to_owned())
                        .collect::<Vec<_>>()
                ),
                "{}",
                test_case.description
            );
            close_test_store(fixture).await;
        });
    }
}

#[test]
fn given_a_group_run_when_a_person_retries_a_member_it_cannot_then_each_request_is_refused_without_a_new_attempt()
 {
    let expected_refusals = [
        "invalid control-plane data: marts_job hasn't started yet",
        "invalid control-plane data: inventory_job is not a member of this job group run",
        "invalid control-plane data: staging_job has no unfinished nodes; retry the whole job instead",
        "invalid control-plane data: group run has ended; start a new run instead",
    ];
    let test_cases = [
        MemberRetryRefusalTestCase {
            description: "SQLite",
            backend: Backend::Sqlite,
            expected_refusals,
        },
        MemberRetryRefusalTestCase {
            description: "PostgreSQL",
            backend: Backend::Postgres,
            expected_refusals,
        },
    ];
    for test_case in test_cases {
        run(async {
            let Some(fixture) = open_test_store(test_case.backend).await else {
                return;
            };
            let (refusals, attempts) = refused_member_retries(&fixture.store).await;
            assert_eq!(
                (refusals, attempts),
                (test_case.expected_refusals.map(str::to_owned).to_vec(), 1),
                "{}: each request is refused and none queued an attempt",
                test_case.description
            );
            close_test_store(fixture).await;
        });
    }
}

#[test]
fn given_a_running_member_when_a_person_retries_it_then_it_is_stopped_and_the_group_waits_for_the_next_attempt()
 {
    let test_cases = [
        RunningMemberRetryTestCase {
            description: "SQLite: unfinished nodes",
            backend: Backend::Sqlite,
            scope: RetryMemberScope::UnfinishedNodes,
            expected_selection: &["inventory", "products"],
        },
        RunningMemberRetryTestCase {
            description: "SQLite: whole job",
            backend: Backend::Sqlite,
            scope: RetryMemberScope::WholeJob,
            expected_selection: &["customers", "inventory", "products"],
        },
        RunningMemberRetryTestCase {
            description: "PostgreSQL: unfinished nodes",
            backend: Backend::Postgres,
            scope: RetryMemberScope::UnfinishedNodes,
            expected_selection: &["inventory", "products"],
        },
        RunningMemberRetryTestCase {
            description: "PostgreSQL: whole job",
            backend: Backend::Postgres,
            scope: RetryMemberScope::WholeJob,
            expected_selection: &["customers", "inventory", "products"],
        },
    ];
    for test_case in test_cases {
        run(async {
            let Some(fixture) = open_test_store(test_case.backend).await else {
                return;
            };
            let outcome = retry_a_running_member(&fixture.store, test_case.scope).await;
            assert_eq!(
                outcome,
                RunningRetryOutcome {
                    applied: true,
                    stopping: ("running".into(), true),
                    attempt: (
                        true,
                        true,
                        Some(2),
                        test_case
                            .expected_selection
                            .iter()
                            .map(|node| (*node).to_owned())
                            .collect()
                    ),
                    dependent: "marts_job".into(),
                    group: "success".into(),
                },
                "{}: the running attempt is asked to stop, attempt 2 builds what the scope selects, and the stopped attempt doesn't fail the group",
                test_case.description
            );
            close_test_store(fixture).await;
        });
    }
}

#[test]
fn given_a_member_waiting_out_its_retry_delay_when_a_person_retries_it_then_their_attempt_replaces_the_retry()
 {
    let test_cases = [
        ReplacedMemberRetryTestCase {
            description: "SQLite",
            backend: Backend::Sqlite,
            expected_applied: [true, false],
            expected_automatic: "cancelled",
            expected_group: "success",
        },
        ReplacedMemberRetryTestCase {
            description: "PostgreSQL",
            backend: Backend::Postgres,
            expected_applied: [true, false],
            expected_automatic: "cancelled",
            expected_group: "success",
        },
    ];
    for test_case in test_cases {
        run(async {
            let Some(fixture) = open_test_store(test_case.backend).await else {
                return;
            };
            let outcome = replace_a_waiting_retry(&fixture.store).await;
            assert_eq!(
                (
                    outcome.applied,
                    &outcome.queued_attempts,
                    outcome.automatic.as_str(),
                    outcome.marts_waits_for_the_person,
                    outcome.person_attempt_first,
                    outcome.group.as_str()
                ),
                (
                    test_case.expected_applied.to_vec(),
                    &outcome.expected_attempts,
                    test_case.expected_automatic,
                    true,
                    true,
                    test_case.expected_group
                ),
                "{}: the same request queues one attempt, try 2 in place of the cancelled automatic retry; marts waits for it, it starts at once, and the group succeeds",
                test_case.description
            );
            close_test_store(fixture).await;
        });
    }
}
