use crate::reclaim::{pages, seed_instances, set_auto_vacuum};
use crate::store_helpers::{close_test_store, migrate_store, open_test_store, run};
use crate::store_test_types::Backend;
use crate::test_types::SqliteReclaimTestCase;
use dagnet_server::{
    health::main::reclaim_sqlite_space::reclaim_sqlite_space,
    platform::main::maintenance::prune_location_history::prune_location_history,
};
#[test]
fn given_a_sqlite_store_when_pruning_frees_most_of_it_then_the_file_shrinks() {
    let test_cases = [
        SqliteReclaimTestCase {
            description: "a store in incremental mode frees pages step by step",
            auto_vacuum: "INCREMENTAL",
            expected_mode: 2,
        },
        SqliteReclaimTestCase {
            description: "a store without incremental mode is vacuumed into it once",
            auto_vacuum: "NONE",
            expected_mode: 2,
        },
    ];
    for test_case in test_cases {
        run(async {
            let fixture_store = open_test_store(Backend::Sqlite).await.expect("store");
            let store = &fixture_store.store;
            migrate_store(store).await.expect("migrate");
            set_auto_vacuum(store, test_case.auto_vacuum);
            seed_instances(store).await;
            let before = pages(store);
            prune_location_history(store).await.expect("prune");
            assert!(
                reclaim_sqlite_space(store).await.expect("reclaim"),
                "{}: one pass reclaims space",
                test_case.description
            );
            let after = pages(store);
            assert_eq!(
                (before.1, after.1),
                (48, 1),
                "only the live instance remains"
            );
            assert!(
                after.0 * 2 < before.0,
                "{}: the file shrinks from {} to {} pages",
                test_case.description,
                before.0,
                after.0
            );
            assert_eq!(
                after.2, test_case.expected_mode,
                "{}: the store reclaims space incrementally from now on",
                test_case.description
            );
            close_test_store(fixture_store).await;
        });
    }
}
