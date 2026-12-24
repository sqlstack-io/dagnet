//! A group run that ends failed names each root failure, with the jobs and nodes it held back.

use crate::runs::groups_helpers::root_failures_after;
use crate::runs::test_types::GroupRootFailureTestCase;
use crate::store_helpers::{close_test_store, open_test_store, run};
use crate::store_test_types::Backend;
use dagnet_server::group_outcomes::models::JobGroupRootFailure;

const CHAIN: &[(&str, &str, &[&str])] = &[
    ("staging_job", "customers", &[]),
    ("marts_job", "orders", &["staging_job"]),
    ("inventory_job", "inventory", &["marts_job"]),
];
/// Two members build `customers`; the second fails it.
const SHARED: &[(&str, &str, &[&str])] = &[
    ("staging_job", "customers", &[]),
    ("restage_job", "customers", &[]),
    ("marts_job", "orders", &["restage_job", "staging_job"]),
];
const TWO_ROOTS: &[(&str, &str, &[&str])] = &[
    ("staging_job", "customers", &[]),
    ("products_job", "products", &[]),
    ("marts_job", "orders", &["staging_job"]),
    ("inventory_job", "inventory", &["products_job"]),
];

#[test]
fn given_a_group_run_with_failed_members_when_it_ends_then_its_root_failures_name_what_each_held_back()
 {
    let test_cases = [
        GroupRootFailureTestCase {
            description: "SQLite: one root failure held back two later jobs through a skipped one",
            backend: Backend::Sqlite,
            members: CHAIN,
            failing: &["staging_job"],
            expected_root_failures: &[(
                "staging_job",
                "customers",
                &["inventory_job", "marts_job"],
                &["inventory", "orders"],
            )],
        },
        GroupRootFailureTestCase {
            description: "SQLite: two independent root failures, each with its own job held back",
            backend: Backend::Sqlite,
            members: TWO_ROOTS,
            failing: &["staging_job", "products_job"],
            expected_root_failures: &[
                (
                    "products_job",
                    "products",
                    &["inventory_job"],
                    &["inventory"],
                ),
                ("staging_job", "customers", &["marts_job"], &["orders"]),
            ],
        },
        GroupRootFailureTestCase {
            description: "SQLite: a group run that succeeds has no root failure",
            backend: Backend::Sqlite,
            members: TWO_ROOTS,
            failing: &[],
            expected_root_failures: &[],
        },
        GroupRootFailureTestCase {
            description: "SQLite: a node two members build is held back by the one that failed it",
            backend: Backend::Sqlite,
            members: SHARED,
            failing: &["restage_job"],
            expected_root_failures: &[("restage_job", "customers", &["marts_job"], &["orders"])],
        },
        GroupRootFailureTestCase {
            description: "PostgreSQL: one root failure held back two later jobs through a skipped one",
            backend: Backend::Postgres,
            members: CHAIN,
            failing: &["staging_job"],
            expected_root_failures: &[(
                "staging_job",
                "customers",
                &["inventory_job", "marts_job"],
                &["inventory", "orders"],
            )],
        },
        GroupRootFailureTestCase {
            description: "PostgreSQL: two independent root failures, each with its own job held back",
            backend: Backend::Postgres,
            members: TWO_ROOTS,
            failing: &["staging_job", "products_job"],
            expected_root_failures: &[
                (
                    "products_job",
                    "products",
                    &["inventory_job"],
                    &["inventory"],
                ),
                ("staging_job", "customers", &["marts_job"], &["orders"]),
            ],
        },
        GroupRootFailureTestCase {
            description: "PostgreSQL: a group run that succeeds has no root failure",
            backend: Backend::Postgres,
            members: TWO_ROOTS,
            failing: &[],
            expected_root_failures: &[],
        },
        GroupRootFailureTestCase {
            description: "PostgreSQL: a node two members build is held back by the one that failed it",
            backend: Backend::Postgres,
            members: SHARED,
            failing: &["restage_job"],
            expected_root_failures: &[("restage_job", "customers", &["marts_job"], &["orders"])],
        },
    ];
    for test_case in test_cases {
        run(async {
            let Some(fixture) = open_test_store(test_case.backend).await else {
                return;
            };
            let read =
                root_failures_after(&fixture.store, test_case.members, test_case.failing).await;
            assert_eq!(
                read,
                test_case
                    .expected_root_failures
                    .iter()
                    .map(|(job, node, jobs, nodes)| JobGroupRootFailure {
                        job_key: (*job).into(),
                        node_key: Some((*node).into()),
                        blocked_jobs: jobs.iter().map(|j| (*j).into()).collect(),
                        blocked_nodes: nodes.iter().map(|n| (*n).into()).collect(),
                        blocked_node_count: i64::try_from(nodes.len()).expect("count"),
                    })
                    .collect::<Vec<_>>(),
                "{}",
                test_case.description
            );
            close_test_store(fixture).await;
        });
    }
}
