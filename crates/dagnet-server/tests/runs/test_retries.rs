//! A job's retry policy reruns its failed run until the retries are spent, a retry waits out its delay, cancelling a waiting retry ends the chain, and a run a person cancelled isn't retried.

use crate::runs::groups_helpers::{retried_after_cancels, retry_job_runs};
use crate::runs::test_types::{CancelledRetryTestCase, RetryChainTestCase};
use crate::store_helpers::{close_test_store, open_test_store, run};
use crate::store_test_types::Backend;
use dagnet_server::runs::models::{NodeOutcome, RunOutcome};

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

#[test]
fn given_cancelled_nodes_when_a_job_retries_then_only_runs_nobody_cancelled_retry_and_they_retry_every_unfinished_node()
 {
    let test_cases = [
        CancelledRetryTestCase {
            description: "orders owns retries but has not run yet",
            outcomes: [
                NodeOutcome::Success,
                NodeOutcome::Success,
                NodeOutcome::NotRun,
            ],
            run_outcome: RunOutcome::Failed,
            cancel_requests: 0,
            expected_retried: vec!["orders"],
        },
        CancelledRetryTestCase {
            description: "orders exhausted its own retries, inventory can still recover",
            outcomes: [
                NodeOutcome::Success,
                NodeOutcome::Failed,
                NodeOutcome::Failed,
            ],
            run_outcome: RunOutcome::Failed,
            cancel_requests: 0,
            expected_retried: vec!["inventory"],
        },
        CancelledRetryTestCase {
            description: "a person cancels mid-chain",
            outcomes: [
                NodeOutcome::Success,
                NodeOutcome::Cancelled,
                NodeOutcome::Cancelled,
            ],
            run_outcome: RunOutcome::Cancelled,
            cancel_requests: 1,
            expected_retried: vec![],
        },
        CancelledRetryTestCase {
            description: "a person cancels after a failure",
            outcomes: [
                NodeOutcome::Success,
                NodeOutcome::Failed,
                NodeOutcome::Cancelled,
            ],
            run_outcome: RunOutcome::Failed,
            cancel_requests: 1,
            expected_retried: vec![],
        },
        CancelledRetryTestCase {
            description: "a failed run nobody cancelled retries its cancelled node too",
            outcomes: [
                NodeOutcome::Failed,
                NodeOutcome::Cancelled,
                NodeOutcome::Cancelled,
            ],
            run_outcome: RunOutcome::Failed,
            cancel_requests: 0,
            expected_retried: vec!["customers", "inventory", "orders"],
        },
        CancelledRetryTestCase {
            description: "a run with a success nobody cancelled retries failed and cancelled nodes",
            outcomes: [
                NodeOutcome::Success,
                NodeOutcome::Failed,
                NodeOutcome::Cancelled,
            ],
            run_outcome: RunOutcome::Failed,
            cancel_requests: 0,
            expected_retried: vec!["inventory", "orders"],
        },
        CancelledRetryTestCase {
            description: "a stopped run process with only cancelled nodes left retries them",
            outcomes: [
                NodeOutcome::Success,
                NodeOutcome::Cancelled,
                NodeOutcome::Cancelled,
            ],
            run_outcome: RunOutcome::Failed,
            cancel_requests: 0,
            expected_retried: vec!["inventory", "orders"],
        },
    ];
    for test_case in test_cases {
        for backend in [Backend::Sqlite, Backend::Postgres] {
            run(async {
                let Some(fixture) = open_test_store(backend).await else {
                    return;
                };
                let retried = retried_after_cancels(
                    &fixture.store,
                    (
                        test_case.outcomes,
                        test_case.run_outcome,
                        test_case.cancel_requests,
                    ),
                )
                .await;
                assert_eq!(
                    retried, test_case.expected_retried,
                    "{}",
                    test_case.description
                );
                close_test_store(fixture).await;
            });
        }
    }
}
