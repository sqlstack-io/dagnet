//! A run takes all the slots of its job concurrency limits at once or none, each location has its own slots, and a server cap lowers a job concurrency limit but never raises it.

use crate::location_helpers::create_location;
use crate::runs::claims_helpers::{
    RunWithJobConcurrencyLimits, claimed_under_job_concurrency_limits, published_snapshot,
};
use crate::runs::helpers::TARGET;
use crate::runs::test_types::{JobConcurrencyLimitAmountTestCase, ProjectLimitTestCase};
use crate::store_helpers::{close_test_store, migrate_store, open_test_store, run};
use crate::store_test_types::Backend;
use dagnet_control::scheduler::main::acquire_lease::acquire_lease;
use uuid::Uuid;

#[test]
fn given_a_project_limit_and_a_server_cap_when_claiming_then_each_location_runs_up_to_the_lower_of_them()
 {
    let test_cases = [
        ProjectLimitTestCase {
            description: "SQLite: the project's limit holds without a server cap",
            backend: Backend::Sqlite,
            project_limit: 2,
            server_cap: &[],
            expected_running_per_location: [2, 2],
        },
        ProjectLimitTestCase {
            description: "SQLite: a lower server cap lowers the project's limit",
            backend: Backend::Sqlite,
            project_limit: 2,
            server_cap: &[("warehouse", 1)],
            expected_running_per_location: [1, 1],
        },
        ProjectLimitTestCase {
            description: "PostgreSQL: a higher server cap never raises the project's limit",
            backend: Backend::Postgres,
            project_limit: 1,
            server_cap: &[("warehouse", 3)],
            expected_running_per_location: [1, 1],
        },
    ];
    for test_case in test_cases {
        run(async {
            let Some(fixture) = open_test_store(test_case.backend).await else {
                return;
            };
            let store = &fixture.store;
            migrate_store(store).await.expect("migrate");
            let lease = acquire_lease(store, (Uuid::now_v7(), None))
                .await
                .expect("elect")
                .expect("leader");
            let mut running = Vec::new();
            for (index, name) in ["orders", "returns"].into_iter().enumerate() {
                let location = create_location(store, name, "tester")
                    .await
                    .expect("location");
                let snapshot = published_snapshot(store, (location, TARGET)).await;
                let first = u128::try_from(index * 10 + 1).expect("run number");
                let job_concurrency_limits = [("warehouse", 1, test_case.project_limit)];
                let requests: Vec<RunWithJobConcurrencyLimits<'_>> = (first..first + 3)
                    .map(|id| (id, 0, job_concurrency_limits.as_slice()))
                    .collect();
                let (claimed, _) = claimed_under_job_concurrency_limits(
                    store,
                    (&lease, (location, snapshot)),
                    (&requests, test_case.server_cap),
                )
                .await;
                running.push(claimed.len());
            }
            assert_eq!(
                running, test_case.expected_running_per_location,
                "{}: each location has its own slots",
                test_case.description
            );
            close_test_store(fixture).await;
        });
    }
}

#[test]
fn given_job_concurrency_limit_amounts_when_claiming_then_a_run_takes_all_its_slots_at_once_or_none()
 {
    let test_cases = [
        JobConcurrencyLimitAmountTestCase {
            description: "a run holding two of three slots leaves no room for another taking two",
            runs: &[
                (1, 0, &[("supplier_api", 2, 3)]),
                (2, 0, &[("supplier_api", 2, 3)]),
            ],
            caps: &[],
            expected_claimed: &[1],
            expected_slots: &[("supplier_api", 2)],
        },
        JobConcurrencyLimitAmountTestCase {
            description: "a run using two job_concurrency_limits waits when one is full, takes nothing of the other, and goes before later runs of it",
            runs: &[
                (1, 5, &[("warehouse", 1, 1)]),
                (2, 0, &[("supplier_api", 1, 1), ("warehouse", 1, 1)]),
                (3, 0, &[("supplier_api", 1, 1)]),
            ],
            caps: &[],
            expected_claimed: &[1],
            expected_slots: &[("warehouse", 1)],
        },
        JobConcurrencyLimitAmountTestCase {
            description: "a server cap below a run's amount gives it the whole capped amount",
            runs: &[(1, 0, &[("supplier_api", 3, 3)])],
            caps: &[("supplier_api", 2)],
            expected_claimed: &[1],
            expected_slots: &[("supplier_api", 2)],
        },
    ];
    for test_case in test_cases {
        run(async {
            let Some(fixture) = open_test_store(Backend::Sqlite).await else {
                return;
            };
            let store = &fixture.store;
            migrate_store(store).await.expect("migrate");
            let lease = acquire_lease(store, (Uuid::now_v7(), None))
                .await
                .expect("elect")
                .expect("leader");
            let location = create_location(store, "orders", "tester")
                .await
                .expect("location");
            let snapshot = published_snapshot(store, (location, TARGET)).await;
            let (claimed, held) = claimed_under_job_concurrency_limits(
                store,
                (&lease, (location, snapshot)),
                (test_case.runs, test_case.caps),
            )
            .await;
            assert_eq!(
                (claimed, held),
                (
                    test_case.expected_claimed.to_vec(),
                    test_case
                        .expected_slots
                        .iter()
                        .map(|(job_concurrency_limit, count)| (
                            (*job_concurrency_limit).to_owned(),
                            *count
                        ))
                        .collect::<Vec<_>>()
                ),
                "{}: the runs claimed, and the slots they hold",
                test_case.description
            );
            close_test_store(fixture).await;
        });
    }
}
