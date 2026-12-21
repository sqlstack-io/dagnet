use crate::store_helpers::{close_store, close_test_store, open_store, open_test_store, run};
use crate::store_test_types::Backend;
use crate::test_types::MigrationTestCase;
use dagnet_store::migrations::constants::{CORE, DAGNET_SCHEMA};
use dagnet_store::migrations::main::{migrate::migrate, plan_migration::plan_migration};
use dagnet_store::migrations::models::{Component, Migration, MigrationPlan, Schema};
use dagnet_store::store::main::{begin::begin, commit::commit, query::query};
use dagnet_store::store::models::TransactionMode;

const SCHEMA: Schema<'static> = Schema {
    baseline_version: 1,
    components: &[Component {
        migrations: &[],
        ..CORE
    }],
    ..DAGNET_SCHEMA
};
const ORDERS: Component<'static> = Component {
    name: "orders",
    schema: "CREATE TABLE {prefix}orders (id BIGINT PRIMARY KEY); CREATE TABLE {prefix}items (order_id BIGINT REFERENCES {prefix}orders(id))",
    indexes: "",
    migrations: &[],
    leading_statements: |_| Vec::new(),
};
const BASE: Schema<'static> = Schema {
    components: &[SCHEMA.components[0], ORDERS],
    ..SCHEMA
};
const ADD_NOTE: Migration = Migration {
    name: "add_note",
    sqlite: "ALTER TABLE {prefix}orders ADD COLUMN note TEXT",
    postgres: "ALTER TABLE {prefix}orders ADD COLUMN note TEXT",
    step: None,
    rebuilds_views: false,
};
const NEXT: Schema<'static> = Schema {
    components: &[
        SCHEMA.components[0],
        Component {
            schema: "CREATE TABLE {prefix}orders (id BIGINT PRIMARY KEY, note TEXT); CREATE TABLE {prefix}items (order_id BIGINT REFERENCES {prefix}orders(id))",
            migrations: &[ADD_NOTE],
            ..ORDERS
        },
    ],
    ..SCHEMA
};
const HISTORY: Schema<'static> = Schema {
    sqlite_baseline_checksums: &["orders-baseline"],
    postgres_baseline_checksums: &["orders-baseline"],
    migrations: &[Migration {
        sqlite: "CREATE TABLE {prefix}replacement (id BIGINT PRIMARY KEY, note TEXT); \
                 INSERT INTO {prefix}replacement (id) SELECT id FROM {prefix}orders; \
                 DROP TABLE {prefix}orders; ALTER TABLE {prefix}replacement RENAME TO {prefix}orders",
        ..ADD_NOTE
    }],
    components: &[
        SCHEMA.components[0],
        Component {
            migrations: &[],
            ..NEXT.components[1]
        },
    ],
    ..BASE
};

#[test]
fn given_an_unversioned_store_when_upgrading_then_only_known_baselines_preserve_references() {
    let test_cases = [
        MigrationTestCase {
            description: "SQLite rebuild",
            backend: Backend::Sqlite,
            expected_version: 2,
        },
        MigrationTestCase {
            description: "PostgreSQL alteration",
            backend: Backend::Postgres,
            expected_version: 2,
        },
    ];
    for test_case in test_cases {
        run(async {
            let Some(fixture) = open_test_store(test_case.backend).await else {
                return;
            };
            let store = &fixture.store;
            migrate(store, &BASE).await.expect("create");
            let mut tx = begin(store, TransactionMode::Write)
                .await
                .expect("prepare history");
            for sql in [
                "INSERT INTO dgn_orders VALUES (7)",
                "INSERT INTO dgn_items VALUES (7)",
                "DROP TABLE dgn_schema_components",
                "ALTER TABLE dgn_schema_version DROP COLUMN version",
                "UPDATE dgn_schema_version SET checksum='unknown'",
            ] {
                (tx, _) = query(tx, sql, vec![]).await.expect("seed");
            }
            commit(tx).await.expect("commit");
            assert!(plan_migration(store, &HISTORY).await.is_err());
            assert!(migrate(store, &HISTORY).await.is_err());
            let tx = begin(store, TransactionMode::Write)
                .await
                .expect("known baseline");
            let (tx, _) = query(
                tx,
                "UPDATE dgn_schema_version SET checksum='orders-baseline'",
                vec![],
            )
            .await
            .expect("checksum");
            commit(tx).await.expect("commit");
            assert_eq!(
                plan_migration(store, &HISTORY).await.expect("plan").history,
                MigrationPlan::Upgrade {
                    from: 1,
                    to: test_case.expected_version,
                    names: vec!["0002_add_note".into()]
                },
                "{}",
                test_case.description
            );
            migrate(store, &HISTORY).await.expect("upgrade");
            migrate(store, &HISTORY).await.expect("reopen");
            let tx = begin(store, TransactionMode::Read).await.expect("read");
            let (tx, rows) = query(
                tx,
                "SELECT id FROM dgn_orders JOIN dgn_items ON order_id=id WHERE note IS NULL",
                vec![],
            )
            .await
            .expect("join");
            commit(tx).await.expect("finish");
            assert_eq!(rows.len(), 1);
            assert_eq!(rows[0]["id"], 7);
            close_test_store(fixture).await;
        });
    }
}

#[test]
fn given_a_component_migration_when_a_store_opens_then_only_that_component_moves_to_its_new_version()
 {
    let test_cases = [
        MigrationTestCase {
            description: "SQLite",
            backend: Backend::Sqlite,
            expected_version: 2,
        },
        MigrationTestCase {
            description: "PostgreSQL",
            backend: Backend::Postgres,
            expected_version: 2,
        },
    ];
    for test_case in test_cases {
        run(async {
            let Some(fixture) = open_test_store(test_case.backend).await else {
                return;
            };
            let store = &fixture.store;
            let empty = plan_migration(store, &BASE).await.expect("fresh plan");
            assert_eq!(empty.history, MigrationPlan::Create { version: 1 });
            migrate(store, &BASE).await.expect("create");
            let tx = begin(store, TransactionMode::Write).await.expect("seed");
            let (tx, _) = query(tx, "INSERT INTO dgn_orders VALUES (7)", vec![])
                .await
                .expect("order");
            let (tx, _) = query(tx, "INSERT INTO dgn_items VALUES (7)", vec![])
                .await
                .expect("item");
            commit(tx).await.expect("seed committed");
            let plan = plan_migration(store, &NEXT).await.expect("preview");
            assert_eq!(
                plan.components,
                vec![
                    ("core", MigrationPlan::Current { version: 1 }),
                    (
                        "orders",
                        MigrationPlan::Upgrade {
                            from: 1,
                            to: test_case.expected_version,
                            names: vec!["0002_add_note".into()]
                        }
                    )
                ],
                "{}",
                test_case.description
            );
            let replica = open_store(&fixture.address).await.expect("reopen");
            assert_eq!(
                plan_migration(&replica, &NEXT)
                    .await
                    .expect("preview again"),
                plan
            );
            migrate(&replica, &NEXT).await.expect("upgrade");
            migrate(store, &NEXT).await.expect("idempotent reopen");
            assert!(migrate(store, &BASE).await.is_err(), "newer database");
            let drifted = Schema {
                components: &[
                    SCHEMA.components[0],
                    Component {
                        schema: ORDERS.schema,
                        ..NEXT.components[1]
                    },
                ],
                ..NEXT
            };
            assert!(
                plan_migration(store, &drifted).await.is_err(),
                "checksum mismatch"
            );
            assert!(migrate(store, &drifted).await.is_err());
            assert_eq!(
                plan_migration(store, &NEXT)
                    .await
                    .expect("unchanged")
                    .components,
                vec![
                    ("core", MigrationPlan::Current { version: 1 }),
                    (
                        "orders",
                        MigrationPlan::Current {
                            version: test_case.expected_version
                        }
                    )
                ]
            );
            let tx = begin(store, TransactionMode::Read).await.expect("read");
            let (tx, rows) = query(
                tx,
                "SELECT id FROM dgn_orders JOIN dgn_items ON id=order_id WHERE note IS NULL",
                vec![],
            )
            .await
            .expect("references survive");
            commit(tx).await.expect("close read");
            assert_eq!(rows.len(), 1);
            assert_eq!(rows[0]["id"], 7);
            close_store(replica).await;
            close_test_store(fixture).await;
        });
    }
}

#[test]
fn given_a_migration_that_breaks_a_reference_when_migrating_then_it_is_refused_unchanged() {
    let test_cases = [
        MigrationTestCase {
            description: "SQLite",
            backend: Backend::Sqlite,
            expected_version: 2,
        },
        MigrationTestCase {
            description: "PostgreSQL",
            backend: Backend::Postgres,
            expected_version: 2,
        },
    ];
    for test_case in test_cases {
        run(async {
            let Some(fixture) = open_test_store(test_case.backend).await else {
                return;
            };
            let store = &fixture.store;
            migrate(store, &BASE).await.expect("baseline");
            let sql = "ALTER TABLE {prefix}orders ADD COLUMN note TEXT; INSERT INTO {prefix}items VALUES (99)";
            let broken = Schema {
                components: &[
                    SCHEMA.components[0],
                    Component {
                        migrations: &[Migration {
                            sqlite: sql,
                            postgres: sql,
                            ..ADD_NOTE
                        }],
                        ..NEXT.components[1]
                    },
                ],
                ..NEXT
            };
            let before = plan_migration(store, &NEXT).await.expect("pending");
            let error = migrate(store, &broken).await.expect_err("missing order");
            assert!(
                error.to_string().to_lowercase().contains("foreign key"),
                "{}: {error}",
                test_case.description
            );
            assert_eq!(
                plan_migration(store, &NEXT).await.expect("still pending"),
                before
            );
            migrate(store, &NEXT)
                .await
                .expect("column addition rolled back");
            assert_eq!(
                plan_migration(store, &NEXT)
                    .await
                    .expect("applied")
                    .components[1]
                    .1,
                MigrationPlan::Current {
                    version: test_case.expected_version
                }
            );
            close_test_store(fixture).await;
        });
    }
}
