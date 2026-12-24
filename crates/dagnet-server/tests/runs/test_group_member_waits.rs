//! A group member that excludes an upstream member from its waits starts however that member ends, and records how it stood.

use crate::runs::groups_helpers::member_not_waiting_for_one;
use crate::runs::test_types::NotWaitedForTestCase;
use crate::store_helpers::{close_test_store, open_test_store, run};
use crate::store_test_types::Backend;
use dagnet_server::group_outcomes::models::NotWaitedFor;
use dagnet_server::groups::models::RunStatus;

#[test]
fn given_a_member_that_excludes_an_upstream_member_when_it_starts_then_it_records_that_member_for_readers_of_the_location()
 {
    let test_cases = [
        NotWaitedForTestCase {
            description: "SQLite: orders_job starts after staging_job, however products_job ends",
            backend: Backend::Sqlite,
            expected_first: vec!["products_job", "staging_job"],
            expected_not_waited_for: ("products_job", RunStatus::Failed),
        },
        NotWaitedForTestCase {
            description: "PostgreSQL: orders_job starts after staging_job, however products_job ends",
            backend: Backend::Postgres,
            expected_first: vec!["products_job", "staging_job"],
            expected_not_waited_for: ("products_job", RunStatus::Failed),
        },
    ];
    for test_case in test_cases {
        run(async {
            let Some(fixture) = open_test_store(test_case.backend).await else {
                return;
            };
            let (first, waited, recorded, products) =
                member_not_waiting_for_one(&fixture.store).await;
            assert_eq!(
                (
                    first.iter().map(String::as_str).collect::<Vec<_>>(),
                    waited,
                    recorded
                ),
                (
                    test_case.expected_first,
                    true,
                    vec![NotWaitedFor {
                        job_key: test_case.expected_not_waited_for.0.into(),
                        run_id: Some(products),
                        status: Some(test_case.expected_not_waited_for.1),
                    }]
                ),
                "{}: orders_job waits for staging_job only, and records how products_job stood when it started",
                test_case.description
            );
            close_test_store(fixture).await;
        });
    }
}
