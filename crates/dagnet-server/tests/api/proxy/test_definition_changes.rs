//! A republished node whose code changed reads as built from another definition; a node whose code didn't, doesn't.
use crate::proxy::groups::{end, graph};
use crate::proxy::test_types::{DefinitionChangeTestCase, Published};
use crate::{
    store_helpers::{close_test_store, migrate_store, open_test_store, run},
    store_test_types::Backend,
};
use dagnet_server::node_states::types::NodeStateHost;
use dagnet_server::runs::models::RunOutcome;
use dagnet_server::sandbox_workers::models::SandboxWorkerScope;
use dagnet_server::sandbox_workers::types::SupervisedTaskProcess;
use dagnet_server::scheduler::models::{
    AssetClaim, AssetRunHost, AssetScheduler, AssetTaskProcess, SchedulerState,
};
use serde_json::{Value, json};
use std::collections::BTreeSet;
use uuid::Uuid;

#[test]
fn given_a_built_node_when_its_code_identity_changes_on_republish_then_only_that_node_reads_as_changed()
 {
    let test_cases = [
        DefinitionChangeTestCase {
            description: "SQLite",
            backend: Backend::Sqlite,
            expected_changed: [("asset:orders", true), ("asset:returns", false)],
        },
        DefinitionChangeTestCase {
            description: "PostgreSQL",
            backend: Backend::Postgres,
            expected_changed: [("asset:orders", true), ("asset:returns", false)],
        },
    ];
    for test_case in test_cases {
        run(async {
            let Some(fixture) = open_test_store(test_case.backend).await else {
                return;
            };
            let store = &fixture.store;
            migrate_store(store).await.expect("migrate");
            let setup = Published::new(store).await;
            let compiled = |orders: &str| {
                let mut compiled: Value = graph(
                    &json!({"description":"Nightly","jobs":["orders_only_job","counted_job"]}),
                );
                for (node, identity) in [("asset:orders", orders), ("asset:returns", "r1")] {
                    compiled["Ok"]["nodes"]
                        .as_array_mut()
                        .expect("nodes")
                        .iter_mut()
                        .filter(|entry| entry["id"] == node)
                        .for_each(|entry| entry["source_hash"] = json!(identity));
                }
                compiled
            };
            assert_eq!(
                setup.publish_graph(&compiled("o1")).await,
                json!(1),
                "{}",
                test_case.description
            );
            let state = SchedulerState::new(Uuid::now_v7());
            let (state, _) = SchedulerState::scheduler_cycle::<AssetScheduler>(store, state)
                .await
                .expect("schedule");
            let session = (store, state.lease().expect("leader"));
            let scope = SandboxWorkerScope {
                location_id: setup.location_id,
                target: "dev",
                server_url: "http://localhost",
                max_task_processes: std::num::NonZeroUsize::MIN,
                pool_caps: &Default::default(),
            };
            let eligible = BTreeSet::from([(setup.location_id, "dev".to_owned())]);
            AssetTaskProcess::advance(session, scope, &eligible)
                .await
                .expect("advance");
            let claim = AssetClaim::next(session, scope)
                .await
                .expect("claim")
                .expect("the first member");
            end(
                session,
                &claim,
                &[
                    ("asset:orders", RunOutcome::Success),
                    ("asset:returns", RunOutcome::Success),
                ],
            )
            .await;
            assert_eq!(
                setup.publish_graph(&compiled("o2")).await,
                json!(2),
                "{}",
                test_case.description
            );

            let (catalog, states, _) =
                AssetRunHost::read_target(store, (setup.location_id, "dev"), None)
                    .await
                    .expect("node states");
            let changed = test_case.expected_changed.map(|(key, _)| {
                let current = catalog
                    .records
                    .iter()
                    .find(|node| node.key == key)
                    .map(|node| node.definition_hash.clone());
                let built = states
                    .get(key)
                    .and_then(|state| state.definition_hash.clone());
                (key, built.is_some() && built != current)
            });
            assert_eq!(
                changed, test_case.expected_changed,
                "{}",
                test_case.description
            );
            close_test_store(fixture).await;
        });
    }
}
