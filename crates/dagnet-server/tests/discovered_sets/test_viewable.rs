//! A person reads back only the discovered nodes they may view, and the sets and assets those nodes come from.

use crate::discovered_sets::helpers::{
    ITEM_NODES, TARGET, discovered_target, owned_sets, reader, seen_sets,
};
use crate::discovered_sets::test_types::ViewableTestCase;
use crate::store_helpers::{close_test_store, migrate_store, open_test_store, run};
use crate::store_test_types::Backend;
use dagnet_auth::access::models::{BuiltinRole, RoleKey};
use dagnet_server::access::models::Action;
use dagnet_server::api::models::DefaultRole;
use dagnet_server::discovered_sets::main::read_person_discovered::read_person_discovered;

#[test]
fn given_discovered_sets_when_a_person_reads_them_back_then_they_see_only_the_nodes_they_may_view()
{
    let everything = vec![
        (
            "regions",
            vec!["load_customers", "load_orders"],
            vec![
                "asset:load_customers[eu]",
                "asset:load_customers[us]",
                "asset:load_orders[eu]",
                "asset:load_orders[us]",
            ],
        ),
        (
            "warehouses",
            vec!["load_inventory"],
            vec!["asset:load_inventory[north]"],
        ),
    ];
    let test_cases = [
        ViewableTestCase {
            description: "a custom role on one node sees that node, its asset and its set only",
            reader: "one_node_reader",
            published_role: ("one_node", &["asset:load_orders[eu]"]),
            role: RoleKey::Custom("one_node".into()),
            expected_sets: vec![(
                "regions",
                vec!["load_orders"],
                vec!["asset:load_orders[eu]"],
            )],
        },
        ViewableTestCase {
            description: "the built-in viewer role sees every set, asset and node",
            reader: "viewer",
            published_role: ("unassigned", &[]),
            role: RoleKey::Builtin(BuiltinRole::Viewer),
            expected_sets: everything.clone(),
        },
        ViewableTestCase {
            description: "a custom role on every node sees every set, asset and node",
            reader: "every_node_reader",
            published_role: ("every_node", &ITEM_NODES),
            role: RoleKey::Custom("every_node".into()),
            expected_sets: everything,
        },
    ];
    for backend in [Backend::Sqlite, Backend::Postgres] {
        run(async {
            let Some(test_store) = open_test_store(backend).await else {
                return;
            };
            let store = &test_store.store;
            migrate_store(store).await.expect("migrate");
            let (context, administrator, location_id) = discovered_target(store).await;
            for test_case in &test_cases {
                let person = reader(
                    store,
                    (&context, administrator, location_id),
                    (
                        test_case.reader,
                        test_case.published_role,
                        test_case.role.clone(),
                    ),
                )
                .await;
                let readback = read_person_discovered::<Action>(
                    store,
                    (&context, Some(person)),
                    (location_id, TARGET),
                    DefaultRole::None,
                )
                .await
                .expect("the person may read the sets back")
                .expect("published");
                assert_eq!(
                    seen_sets(readback),
                    owned_sets(&test_case.expected_sets),
                    "{} on {backend:?}",
                    test_case.description
                );
            }
            close_test_store(test_store).await;
        });
    }
}
