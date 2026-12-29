//! A run waiting on held nodes names each node's holder in run listings and its log, at a statement cost that doesn't grow with the nodes, until the holder hands them over.

use crate::location_helpers::create_location;
use crate::runs::claims_helpers::{
    fake_request, listed_runs, logged_waits, node_keys, orders_wait_and_release,
    published_snapshot, queue_fake, report,
};
use crate::runs::helpers::TARGET;
use crate::runs::test_types::{FakeChange, FakeHost, WaitEventsTestCase, WaitingForTestCase};
use crate::store_helpers::{close_test_store, migrate_store, open_test_store, run};
use crate::store_test_types::Backend;
use dagnet_control::scheduler::main::acquire_lease::acquire_lease;
use dagnet_server::runs::main::execution::claim_next_run::claim_next_run;
use dagnet_server::runs::models::{NodeWait, NodeWaitKind};
use dagnet_server::runs::types::RunsListing;
use dagnet_store::store::main::{query::query, write::write};
use dagnet_store::store::models::Parameter;
use dagnet_store::store::testing::STATEMENTS;
use std::cell::Cell;
use std::collections::{BTreeMap, BTreeSet};
use uuid::Uuid;

#[test]
fn given_a_run_waiting_on_held_nodes_when_listing_runs_then_waiting_for_names_the_holder_in_one_statement_until_released()
 {
    let test_cases = [
        WaitingForTestCase {
            description: "SQLite run list names the holder of each node a run waits for",
            backend: Backend::Sqlite,
            nodes: 10000,
            expected_last_node: "node_9999",
        },
        WaitingForTestCase {
            description: "PostgreSQL run list names the holder of each node a run waits for",
            backend: Backend::Postgres,
            nodes: 10000,
            expected_last_node: "node_9999",
        },
    ];
    for test_case in test_cases {
        run(async {
            let Some(fixture) = open_test_store(test_case.backend).await else {
                return;
            };
            let store = &fixture.store;
            migrate_store(store).await.expect("migrate");
            let location = create_location(store, "orders", "tester")
                .await
                .expect("location");
            let scope = (
                location,
                published_snapshot(store, (location, TARGET)).await,
            );
            let names: Vec<String> = (0..test_case.nodes)
                .map(|node| format!("node_{node:04}"))
                .collect();
            let nodes: Vec<&str> = names.iter().map(String::as_str).collect();
            let lease = acquire_lease(store, (Uuid::now_v7(), None))
                .await
                .expect("elect")
                .expect("leader");
            let limits = BTreeMap::new();
            let mut refresh = fake_request(scope, 1, 0, &nodes);
            refresh.job_key = Some("orders_refresh_job".into());
            queue_fake(store, &[refresh]).await;
            let holder = claim_next_run::<FakeHost>(store, &lease, &limits, None)
                .await
                .expect("claim")
                .expect("the holder starts");
            report(store, &holder, FakeChange::Started).await;
            queue_fake(store, &[fake_request(scope, 2, 0, &nodes)]).await;
            let waiting = claim_next_run::<FakeHost>(store, &lease, &limits, None)
                .await
                .expect("claim")
                .expect("the waiting run starts");
            report(store, &waiting, FakeChange::Started).await;
            let listed = || async {
                STATEMENTS
                    .scope(Cell::new(0), async {
                        let waiting = listed_runs(store, location, RunsListing::Newest(10, None))
                            .await
                            .0
                            .into_iter()
                            .find(|run| run.run_id.as_u128() == 2)
                            .expect("waiting run")
                            .waiting_for;
                        (waiting, STATEMENTS.with(Cell::get))
                    })
                    .await
            };
            let (all, all_statements) = listed().await;
            assert_eq!(
                all,
                names
                    .iter()
                    .map(|node| NodeWait {
                        node_key: node.clone(),
                        run_id: Some(holder.request.run_id),
                        job_key: Some("orders_refresh_job".into()),
                        kind: None,
                        requested_at: None,
                    })
                    .collect::<Vec<_>>(),
                "{}: every waited-for node names its holder and the holder's job",
                test_case.description
            );
            let released = |node_keys: BTreeSet<String>| {
                let holder = &holder;
                async move {
                    STATEMENTS
                        .scope(Cell::new(0), async {
                            report(store, holder, FakeChange::ClaimsReleased { node_keys }).await;
                            STATEMENTS.with(Cell::get)
                        })
                        .await
                }
            };
            let many_released = released(node_keys(&nodes[..test_case.nodes - 1])).await;
            let (last, last_statements) = listed().await;
            assert_eq!(
                last,
                vec![NodeWait {
                    node_key: test_case.expected_last_node.into(),
                    run_id: Some(holder.request.run_id),
                    job_key: Some("orders_refresh_job".into()),
                    kind: None,
                    requested_at: None,
                }],
                "{}: released nodes are no longer waited for",
                test_case.description
            );
            assert_eq!(
                all_statements, last_statements,
                "{}: the run list reads waits in statements that do not grow per node",
                test_case.description
            );
            assert_eq!(
                released(node_keys(&[test_case.expected_last_node])).await,
                many_released,
                "{}: handing nodes over takes statements that do not grow per node",
                test_case.description
            );
            assert!(
                listed().await.0.is_empty(),
                "{}: nothing is waited for once every claim is released",
                test_case.description
            );
            write(store, |tx| async move {
                let now = tx.now;
                query(tx,"INSERT INTO dgn_node_resource_waits(run_id,node_key,attempt,requested_at) VALUES($1,$2,1,$3)",
                    vec![Parameter::Id(Uuid::from_u128(2)), Parameter::Text(test_case.expected_last_node.into()), Parameter::Time(now)]).await
            }).await.expect("ready node waits for capacity");
            let (capacity, statements) = listed().await;
            assert_eq!(statements, all_statements);
            assert_eq!(capacity.len(), 1);
            assert_eq!(capacity[0].kind, Some(NodeWaitKind::CapacityBusy));
            assert!(capacity[0].requested_at.is_some());
            assert!(capacity[0].run_id.is_none() && capacity[0].job_key.is_none());
            close_test_store(fixture).await;
        });
    }
}

#[test]
fn given_a_run_waiting_on_a_held_node_when_the_holder_releases_it_then_the_log_records_the_wait_and_its_release()
 {
    let test_cases = [
        WaitEventsTestCase {
            description: "SQLite log names a holder in the waiting run's location",
            backend: Backend::Sqlite,
            holder_location: 0,
            expected_holder: Some(1),
        },
        WaitEventsTestCase {
            description: "SQLite log leaves a holder in another location unnamed",
            backend: Backend::Sqlite,
            holder_location: 1,
            expected_holder: None,
        },
        WaitEventsTestCase {
            description: "PostgreSQL log names a holder in the waiting run's location",
            backend: Backend::Postgres,
            holder_location: 0,
            expected_holder: Some(1),
        },
        WaitEventsTestCase {
            description: "PostgreSQL log leaves a holder in another location unnamed",
            backend: Backend::Postgres,
            holder_location: 1,
            expected_holder: None,
        },
    ];
    for test_case in test_cases {
        run(async {
            let Some(fixture) = open_test_store(test_case.backend).await else {
                return;
            };
            let store = &fixture.store;
            migrate_store(store).await.expect("migrate");
            let mut scopes = Vec::new();
            for name in ["orders", "inventory"] {
                let location = create_location(store, name, "tester")
                    .await
                    .expect("location");
                scopes.push((
                    location,
                    published_snapshot(store, (location, TARGET)).await,
                ));
            }
            let lease = acquire_lease(store, (Uuid::now_v7(), None))
                .await
                .expect("elect")
                .expect("leader");
            let limits = BTreeMap::new();
            queue_fake(
                store,
                &[fake_request(
                    scopes[test_case.holder_location],
                    1,
                    0,
                    &["orders"],
                )],
            )
            .await;
            let holder = claim_next_run::<FakeHost>(store, &lease, &limits, None)
                .await
                .expect("claim")
                .expect("the holder starts");
            report(store, &holder, FakeChange::Started).await;
            queue_fake(
                store,
                &[fake_request(scopes[0], 2, 0, &["orders", "customers"])],
            )
            .await;
            claim_next_run::<FakeHost>(store, &lease, &limits, None)
                .await
                .expect("claim")
                .expect("the waiting run starts");
            report(
                store,
                &holder,
                FakeChange::ClaimsReleased {
                    node_keys: node_keys(&["orders"]),
                },
            )
            .await;
            assert_eq!(
                logged_waits(store, 2).await,
                orders_wait_and_release(test_case.expected_holder),
                "{}",
                test_case.description
            );
            close_test_store(fixture).await;
        });
    }
}
