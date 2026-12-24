//! A job's retry policy reruns its failed run until the retries are spent, a retry waits out its delay, and cancelling a waiting retry ends the chain.

use crate::runs::groups_helpers::retry_job_runs;
use crate::runs::test_types::RetryChainTestCase;
use crate::store_helpers::{close_test_store, open_test_store, run};
use crate::store_test_types::Backend;

#[test]
fn given_a_job_with_a_retry_policy_when_its_runs_fail_then_retries_rerun_it_until_spent_or_cancelled()
 {
    let test_cases = [
        RetryChainTestCase {
            description: "SQLite",
            backend: Backend::Sqlite,
            expected_attempts: vec![None, Some(1), Some(2)],
            expected_delayed_waits: vec![vec!["retry_delay 1".into()]],
            expected_inventory: vec!["cancelled", "failed"],
        },
        RetryChainTestCase {
            description: "PostgreSQL",
            backend: Backend::Postgres,
            expected_attempts: vec![None, Some(1), Some(2)],
            expected_delayed_waits: vec![vec!["retry_delay 1".into()]],
            expected_inventory: vec!["cancelled", "failed"],
        },
    ];
    for test_case in test_cases {
        run(async {
            let Some(fixture) = open_test_store(test_case.backend).await else {
                return;
            };
            let outcome = retry_job_runs(&fixture.store).await;
            let source = outcome.source;
            let links: Vec<_> = outcome
                .chain
                .windows(2)
                .map(|pair| (pair[1].1 == Some(pair[0].0), pair[1].2 == Some(source)))
                .collect();
            assert_eq!(
                (
                    outcome.chain.iter().map(|run| run.3).collect::<Vec<_>>(),
                    links,
                    outcome.spent
                ),
                (test_case.expected_attempts, vec![(true, true); 2], true),
                "{}: each retry reruns the run before it under the chain's first run, until the retries are spent",
                test_case.description
            );
            assert_eq!(
                (
                    outcome.early,
                    outcome.delayed_waits,
                    outcome
                        .inventory
                        .iter()
                        .map(String::as_str)
                        .collect::<Vec<_>>()
                ),
                (
                    true,
                    test_case.expected_delayed_waits,
                    test_case.expected_inventory
                ),
                "{}: a retry waits out its delay, and cancelling it ends the chain",
                test_case.description
            );
            close_test_store(fixture).await;
        });
    }
}
