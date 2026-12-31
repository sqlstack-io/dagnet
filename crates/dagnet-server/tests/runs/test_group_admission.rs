//! Group members that share a job concurrency limit slot run one at a time, and a group run and a plain run waiting for the same slot are admitted by priority, then queue order.

use crate::runs::groups_helpers::{
    dispatch_past_an_unserved_group, members_sharing_one_slot, mixed_admission_order,
    overlap_past_a_blocked_group,
};
use crate::runs::test_types::{
    GroupChildLimitTestCase, MixedAdmissionTestCase, OverlapAllowTestCase, UnservedGroupTestCase,
};
use crate::store_helpers::{close_test_store, open_test_store, run};
use crate::store_test_types::Backend;
use std::collections::BTreeMap;

#[test]
fn given_group_children_sharing_a_limit_of_one_when_claiming_then_they_run_one_at_a_time() {
    let test_cases = [
        GroupChildLimitTestCase {
            description: "SQLite: the members take the warehouse slot in turn",
            backend: Backend::Sqlite,
            expected_claimed_together: 1,
            expected_jobs: vec!["load_customers", "load_inventory"],
        },
        GroupChildLimitTestCase {
            description: "PostgreSQL: the members take the warehouse slot in turn",
            backend: Backend::Postgres,
            expected_claimed_together: 1,
            expected_jobs: vec!["load_customers", "load_inventory"],
        },
    ];
    for test_case in test_cases {
        run(async {
            let Some(fixture) = open_test_store(test_case.backend).await else {
                return;
            };
            let (together, slots, jobs) = members_sharing_one_slot(&fixture.store).await;
            assert_eq!(
                (
                    together,
                    slots,
                    jobs.iter().map(String::as_str).collect::<Vec<_>>()
                ),
                (
                    test_case.expected_claimed_together,
                    BTreeMap::from([("warehouse".to_owned(), 1)]),
                    test_case.expected_jobs
                ),
                "{}: one member holds the slot, and the other runs once it is free",
                test_case.description
            );
            close_test_store(fixture).await;
        });
    }
}

#[test]
fn given_mixed_physical_and_parent_waiters_when_admitting_then_priority_and_queue_order_win() {
    let test_cases = [
        MixedAdmissionTestCase {
            description: "SQLite: the higher-priority plain run goes before the group",
            backend: Backend::Sqlite,
            physical_priority: 10,
            parent_priority: 1,
            expected_built: ["inventory", "orders"],
        },
        MixedAdmissionTestCase {
            description: "SQLite: the earlier plain run goes first at equal priority",
            backend: Backend::Sqlite,
            physical_priority: 1,
            parent_priority: 1,
            expected_built: ["inventory", "orders"],
        },
        MixedAdmissionTestCase {
            description: "SQLite: the higher-priority group goes before the plain run",
            backend: Backend::Sqlite,
            physical_priority: 1,
            parent_priority: 10,
            expected_built: ["orders", "inventory"],
        },
        MixedAdmissionTestCase {
            description: "PostgreSQL: the higher-priority plain run goes before the group",
            backend: Backend::Postgres,
            physical_priority: 10,
            parent_priority: 1,
            expected_built: ["inventory", "orders"],
        },
        MixedAdmissionTestCase {
            description: "PostgreSQL: the earlier plain run goes first at equal priority",
            backend: Backend::Postgres,
            physical_priority: 1,
            parent_priority: 1,
            expected_built: ["inventory", "orders"],
        },
        MixedAdmissionTestCase {
            description: "PostgreSQL: the higher-priority group goes before the plain run",
            backend: Backend::Postgres,
            physical_priority: 1,
            parent_priority: 10,
            expected_built: ["orders", "inventory"],
        },
    ];
    for test_case in test_cases {
        run(async {
            let Some(fixture) = open_test_store(test_case.backend).await else {
                return;
            };
            let ended = mixed_admission_order(
                &fixture.store,
                (test_case.physical_priority, test_case.parent_priority),
            )
            .await;
            assert_eq!(
                ended,
                (
                    test_case.expected_built.map(str::to_owned).to_vec(),
                    vec![1, 1],
                    vec!["success".to_owned(), "success".to_owned()],
                    0
                ),
                "{}: each run holds the one slot alone, both end, and the slot is free",
                test_case.description
            );
            close_test_store(fixture).await;
        });
    }
}

#[test]
fn given_an_unserved_queued_group_when_dispatching_an_eligible_scope_then_unknown_child_limits_do_not_block_it()
 {
    let test_cases = [
        UnservedGroupTestCase {
            description: "SQLite",
            backend: Backend::Sqlite,
            expected_statuses: [["queued", "queued"], ["success", "success"]],
        },
        UnservedGroupTestCase {
            description: "PostgreSQL",
            backend: Backend::Postgres,
            expected_statuses: [["queued", "queued"], ["success", "success"]],
        },
    ];
    for test_case in test_cases {
        run(async {
            let Some(fixture) = open_test_store(test_case.backend).await else {
                return;
            };
            let (claimed_served, statuses, held) =
                dispatch_past_an_unserved_group(&fixture.store).await;
            assert_eq!(
                (claimed_served, statuses, held),
                (
                    true,
                    test_case
                        .expected_statuses
                        .map(|location| location.map(str::to_owned).to_vec()),
                    0
                ),
                "{}: the served group runs and ends, the other waits untouched, and no slot stays held",
                test_case.description
            );
            close_test_store(fixture).await;
        });
    }
}

#[test]
fn given_an_older_blocked_allow_group_when_an_independent_generation_is_queued_then_overlap_allow_still_runs()
 {
    let test_cases = [
        OverlapAllowTestCase {
            description: "SQLite",
            backend: Backend::Sqlite,
            expected_groups: ["queued", "running"],
            expected_members: [(1000, "inventory"), (2000, "orders")],
        },
        OverlapAllowTestCase {
            description: "PostgreSQL",
            backend: Backend::Postgres,
            expected_groups: ["queued", "running"],
            expected_members: [(1000, "inventory"), (2000, "orders")],
        },
    ];
    for test_case in test_cases {
        run(async {
            let Some(fixture) = open_test_store(test_case.backend).await else {
                return;
            };
            let ended = overlap_past_a_blocked_group(&fixture.store).await;
            assert_eq!(
                ended,
                (
                    3000,
                    test_case.expected_groups.map(str::to_owned),
                    test_case
                        .expected_members
                        .map(|(group, node)| (group, vec![node.to_owned()]))
                        .to_vec(),
                    vec!["success".to_owned(); 5],
                    0
                ),
                "{}: the newer group runs past the older one its job concurrency limit blocks, which runs once the job_concurrency_limit frees, and all end",
                test_case.description
            );
            close_test_store(fixture).await;
        });
    }
}
