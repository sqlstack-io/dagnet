//! A group member with a retry policy retries inside its group run, its dependents waiting, and the group ends as the retry did.

use crate::runs::groups_helpers::member_retrying_once;
use crate::runs::test_types::MemberRetryTestCase;
use crate::store_helpers::{close_test_store, open_test_store, run};
use crate::store_test_types::Backend;
use dagnet_server::runs::models::{NodeOutcome, RunOutcome};

#[test]
fn given_a_member_with_one_retry_in_a_group_run_when_it_fails_once_then_it_retries_before_its_dependents_and_the_group_ends_as_the_retry_did()
 {
    let recovered = || {
        vec![
            ("staging_job_retried".to_owned(), None),
            ("staging_job_retried".to_owned(), Some(2)),
            ("marts_job".to_owned(), None),
        ]
    };
    let no_retry = || {
        vec![
            ("staging_job_retried".to_owned(), None),
            ("marts_job".to_owned(), None),
        ]
    };
    let test_cases = [
        MemberRetryTestCase {
            description: "SQLite: an exhausted asset prevents partial member recovery",
            backend: Backend::Sqlite,
            staging_nodes: &["customers", "customer_asset"],
            retry_outcome: (NodeOutcome::Success, RunOutcome::Success),
            expected_claims: no_retry(),
            expected_group: "failed",
        },
        MemberRetryTestCase {
            description: "PostgreSQL: an exhausted asset prevents partial member recovery",
            backend: Backend::Postgres,
            staging_nodes: &["customers", "customer_asset"],
            retry_outcome: (NodeOutcome::Success, RunOutcome::Success),
            expected_claims: no_retry(),
            expected_group: "failed",
        },
        MemberRetryTestCase {
            description: "SQLite: the retry recovers and marts runs",
            staging_nodes: &["customers"],
            backend: Backend::Sqlite,
            retry_outcome: (NodeOutcome::Success, RunOutcome::Success),
            expected_claims: recovered(),
            expected_group: "success",
        },
        MemberRetryTestCase {
            description: "SQLite: the retry fails too, so marts runs partial and fails, and the group fails",
            staging_nodes: &["customers"],
            backend: Backend::Sqlite,
            retry_outcome: (NodeOutcome::Failed, RunOutcome::Failed),
            expected_claims: recovered(),
            expected_group: "failed",
        },
        MemberRetryTestCase {
            description: "PostgreSQL: the retry recovers and marts runs",
            staging_nodes: &["customers"],
            backend: Backend::Postgres,
            retry_outcome: (NodeOutcome::Success, RunOutcome::Success),
            expected_claims: recovered(),
            expected_group: "success",
        },
        MemberRetryTestCase {
            description: "PostgreSQL: the retry fails too, so marts runs partial and fails, and the group fails",
            staging_nodes: &["customers"],
            backend: Backend::Postgres,
            retry_outcome: (NodeOutcome::Failed, RunOutcome::Failed),
            expected_claims: recovered(),
            expected_group: "failed",
        },
    ];
    for test_case in test_cases {
        run(async {
            let Some(fixture) = open_test_store(test_case.backend).await else {
                return;
            };
            let (claimed, group) = member_retrying_once(
                &fixture.store,
                test_case.staging_nodes,
                test_case.retry_outcome,
            )
            .await;
            assert_eq!(
                (claimed, group.as_str()),
                (test_case.expected_claims, test_case.expected_group),
                "{}",
                test_case.description
            );
            close_test_store(fixture).await;
        });
    }
}
