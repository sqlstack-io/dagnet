use crate::migration_helpers::{listed_names, run_outside_transaction, while_building, while_held};
use crate::store_helpers::{close_store, close_test_store, open_store, open_test_store, run};
use crate::store_test_types::Backend;
use crate::test_types::{
    BuildingConcurrentIndexTestCase, ConcurrentIndexTestCase, ConcurrentOpenersTestCase,
    FailedConcurrentBuildTestCase, HeldConcurrentIndexTestCase, InvalidLeftoverTestCase,
    MalformedConcurrentIndexTestCase, MigrationTestCase, OtherSchemaIndexTestCase,
};
use dagnet_store::migrations::constants::{CORE, DAGNET_SCHEMA};
use dagnet_store::migrations::main::{
    apply_migrations::apply_migrations, migrate::migrate, plan_migration::plan_migration,
};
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
    concurrent_indexes: "",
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

const NOTE_INDEX: &str =
    "CREATE UNIQUE INDEX IF NOT EXISTS {prefix}orders_note ON {prefix}orders(note)";
/// The migration that brings the concurrent note index; its index builds on every open, so it changes no table.
const ADD_NOTE_INDEX: Migration = Migration {
    name: "add_note_index",
    sqlite: "",
    postgres: "",
    ..ADD_NOTE
};
/// `NEXT` with a concurrent unique index on each order's note.
const NOTED: Schema<'static> = Schema {
    components: &[
        SCHEMA.components[0],
        Component {
            concurrent_indexes: NOTE_INDEX,
            migrations: &[ADD_NOTE, ADD_NOTE_INDEX],
            ..NEXT.components[1]
        },
    ],
    ..SCHEMA
};
/// The migration that brings a second concurrent index, listed after the note index.
const ADD_KEYED_NOTE_INDEX: Migration = Migration {
    name: "add_keyed_note_index",
    ..ADD_NOTE_INDEX
};
/// `NOTED` with a second concurrent index listed after the unique note index.
const NOTED_THEN_KEYED: Schema<'static> = Schema {
    components: &[
        SCHEMA.components[0],
        Component {
            concurrent_indexes: "CREATE UNIQUE INDEX IF NOT EXISTS {prefix}orders_note ON {prefix}orders(note); \
                CREATE INDEX IF NOT EXISTS {prefix}orders_keyed_note ON {prefix}orders(id, note)",
            migrations: &[ADD_NOTE, ADD_NOTE_INDEX, ADD_KEYED_NOTE_INDEX],
            ..NEXT.components[1]
        },
    ],
    ..SCHEMA
};
/// `NEXT` with the concurrent index but without the migration that brings it.
const UNMIGRATED_NOTE_INDEX: Schema<'static> = Schema {
    components: &[
        SCHEMA.components[0],
        Component {
            concurrent_indexes: NOTE_INDEX,
            ..NEXT.components[1]
        },
    ],
    ..SCHEMA
};
/// `NOTED` with its concurrent index written without `IF NOT EXISTS`.
const MALFORMED_NOTE_INDEX: Schema<'static> = Schema {
    components: &[
        SCHEMA.components[0],
        Component {
            concurrent_indexes: "CREATE UNIQUE INDEX {prefix}orders_note ON {prefix}orders(note)",
            migrations: &[ADD_NOTE, ADD_NOTE_INDEX],
            ..NEXT.components[1]
        },
    ],
    ..SCHEMA
};
/// `NOTED` with an index its migration creates in the same transaction, on the table the concurrent index is built on.
const NOTED_AND_KEYED: Schema<'static> = Schema {
    components: &[
        SCHEMA.components[0],
        Component {
            indexes: "CREATE INDEX IF NOT EXISTS {prefix}orders_keyed ON {prefix}orders(id, note)",
            ..NOTED.components[1]
        },
    ],
    ..SCHEMA
};
/// `NOTED` with an index every open creates on PostgreSQL, on the table the concurrent index is built on, as SQLBuild's Recall index is.
const NOTED_AND_OPENED: Schema<'static> = Schema {
    postgres_open_statements: &[
        "CREATE INDEX IF NOT EXISTS {prefix}orders_opened ON {prefix}orders(note, id)",
    ],
    ..NOTED_THEN_KEYED
};
/// How long an open may take while another session holds a lock it must not wait on.
const HELD_OPEN_SECONDS: u64 = 10;
const POSTGRES_VALID_ORDER_INDEXES: &str = "SELECT c.relname AS name FROM pg_index i \
    JOIN pg_class c ON c.oid = i.indexrelid WHERE i.indrelid = to_regclass('dgn_orders') \
    AND i.indisvalid AND NOT i.indisprimary";

/// Every index, valid or not, on the `elsewhere` schema's orders table, which another store owns.
const POSTGRES_ELSEWHERE_ORDER_INDEXES: &str = "SELECT c.relname AS name FROM pg_index i \
    JOIN pg_class c ON c.oid = i.indexrelid WHERE i.indrelid = to_regclass('elsewhere.dgn_orders') \
    AND NOT i.indisprimary";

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

#[test]
fn given_a_concurrent_index_when_a_store_opens_then_it_is_built_valid_and_needs_a_migration_of_its_own()
 {
    let test_cases = [
        ConcurrentIndexTestCase {
            description: "SQLite builds it in the open's transaction",
            backend: Backend::Sqlite,
            interrupted_build: &[],
            list_valid_indexes: "SELECT name FROM sqlite_master WHERE type = 'index' \
                AND tbl_name = 'dgn_orders' AND sql IS NOT NULL",
            expected_failed_statements: vec![],
            expected_valid_indexes: vec!["dgn_orders_note"],
        },
        ConcurrentIndexTestCase {
            description: "PostgreSQL builds it concurrently after the open commits",
            backend: Backend::Postgres,
            interrupted_build: &[],
            list_valid_indexes: POSTGRES_VALID_ORDER_INDEXES,
            expected_failed_statements: vec![],
            expected_valid_indexes: vec!["dgn_orders_note"],
        },
        ConcurrentIndexTestCase {
            description: "PostgreSQL drops the invalid index an interrupted build left and builds it again",
            backend: Backend::Postgres,
            interrupted_build: &[
                "INSERT INTO dgn_orders (id, note) VALUES (1, 'same'), (2, 'same')",
                "CREATE UNIQUE INDEX CONCURRENTLY dgn_orders_note ON dgn_orders(note)",
                "DELETE FROM dgn_orders WHERE id = 2",
            ],
            list_valid_indexes: POSTGRES_VALID_ORDER_INDEXES,
            expected_failed_statements: vec![1],
            expected_valid_indexes: vec!["dgn_orders_note"],
        },
    ];
    for test_case in test_cases {
        run(async {
            let Some(fixture) = open_test_store(test_case.backend).await else {
                return;
            };
            let Some(fresh) = open_test_store(test_case.backend).await else {
                return;
            };
            let store = &fixture.store;
            migrate(store, &NEXT).await.expect("store before the index");
            let failed = run_outside_transaction(store, test_case.interrupted_build).await;
            assert!(
                migrate(store, &UNMIGRATED_NOTE_INDEX).await.is_err(),
                "{}: a concurrent index changes the component's checksum, so it needs a migration",
                test_case.description
            );
            migrate(store, &NOTED).await.expect("upgrade");
            migrate(store, &NOTED).await.expect("reopen");
            migrate(&fresh.store, &NOTED).await.expect("create");
            assert_eq!(
                (
                    failed,
                    listed_names(store, test_case.list_valid_indexes).await,
                    listed_names(&fresh.store, test_case.list_valid_indexes).await,
                ),
                (
                    test_case.expected_failed_statements.clone(),
                    test_case
                        .expected_valid_indexes
                        .iter()
                        .map(|name| (*name).to_owned())
                        .collect::<Vec<String>>(),
                    test_case
                        .expected_valid_indexes
                        .iter()
                        .map(|name| (*name).to_owned())
                        .collect::<Vec<String>>(),
                ),
                "{}: the upgraded store and a store created at the same version hold the same valid indexes",
                test_case.description
            );
            close_test_store(fresh).await;
            close_test_store(fixture).await;
        });
    }
}

#[test]
fn given_a_concurrent_index_in_another_form_when_a_store_opens_then_it_is_refused_before_anything_changes()
 {
    let test_cases = [
        MalformedConcurrentIndexTestCase {
            description: "SQLite",
            backend: Backend::Sqlite,
            expected_still_pending: true,
        },
        MalformedConcurrentIndexTestCase {
            description: "PostgreSQL",
            backend: Backend::Postgres,
            expected_still_pending: true,
        },
    ];
    for test_case in test_cases {
        run(async {
            let Some(fixture) = open_test_store(test_case.backend).await else {
                return;
            };
            let store = &fixture.store;
            migrate(store, &NEXT).await.expect("store before the index");
            let refused = migrate(store, &MALFORMED_NOTE_INDEX).await.is_err();
            let pending = matches!(
                plan_migration(store, &NOTED)
                    .await
                    .expect("plan")
                    .components[1]
                    .1,
                MigrationPlan::Upgrade { .. }
            );
            close_test_store(fixture).await;
            assert_eq!(
                (refused, pending),
                (true, test_case.expected_still_pending),
                "{}: the statement is refused before its migration is recorded",
                test_case.description
            );
        });
    }
}

#[test]
fn given_another_session_holding_the_table_or_the_build_when_a_postgresql_store_opens_then_it_returns_without_waiting()
 {
    let test_cases = [
        HeldConcurrentIndexTestCase {
            description: "a valid index is left alone while a build or vacuum holds its table",
            built_before: &NOTED,
            held: "LOCK TABLE dgn_orders IN SHARE UPDATE EXCLUSIVE MODE",
            expected_valid_while_held: vec!["dgn_orders_note"],
            expected_valid_after: vec!["dgn_orders_note"],
        },
        HeldConcurrentIndexTestCase {
            description: "another opener holding the build lock builds the index, and this open skips it",
            built_before: &NEXT,
            held: "SELECT pg_advisory_xact_lock({key})",
            expected_valid_while_held: vec![],
            expected_valid_after: vec!["dgn_orders_note"],
        },
    ];
    for test_case in test_cases {
        run(async {
            let Some(fixture) = open_test_store(Backend::Postgres).await else {
                return;
            };
            let store = &fixture.store;
            migrate(store, test_case.built_before)
                .await
                .expect("store before the held open");
            let opened = while_held(store, test_case.held, async {
                tokio::time::timeout(
                    std::time::Duration::from_secs(HELD_OPEN_SECONDS),
                    migrate(store, &NOTED),
                )
                .await
                .is_ok_and(|opened| opened.is_ok())
            })
            .await;
            let while_held_valid = listed_names(store, POSTGRES_VALID_ORDER_INDEXES).await;
            migrate(store, &NOTED).await.expect("open once released");
            let after = listed_names(store, POSTGRES_VALID_ORDER_INDEXES).await;
            close_test_store(fixture).await;
            let names = |expected: &[&str]| -> Vec<String> {
                expected.iter().map(|name| (*name).to_owned()).collect()
            };
            assert_eq!(
                (opened, while_held_valid, after),
                (
                    true,
                    names(&test_case.expected_valid_while_held),
                    names(&test_case.expected_valid_after)
                ),
                "{}",
                test_case.description
            );
        });
    }
}

#[test]
fn given_another_server_building_a_concurrent_index_mid_build_when_a_postgresql_store_opens_then_it_does_not_wait_for_the_build()
 {
    let test_cases = [
        BuildingConcurrentIndexTestCase {
            description: "an index the open creates in its transaction already exists on the table being built",
            schema: &NOTED_AND_KEYED,
            expected_valid: vec!["dgn_orders_held", "dgn_orders_keyed", "dgn_orders_note"],
        },
        BuildingConcurrentIndexTestCase {
            description: "an index an open statement creates already exists on the table being built",
            schema: &NOTED_AND_OPENED,
            expected_valid: vec![
                "dgn_orders_held",
                "dgn_orders_keyed_note",
                "dgn_orders_note",
                "dgn_orders_opened",
            ],
        },
    ];
    for test_case in test_cases {
        run(async {
            let Some(fixture) = open_test_store(Backend::Postgres).await else {
                return;
            };
            let store = &fixture.store;
            migrate(store, test_case.schema)
                .await
                .expect("the first server opens the store");
            let other = open_store(&fixture.address)
                .await
                .expect("the other server");
            let (opened, built) = while_building(
                (store, &other),
                (
                    "SELECT count(*) FROM dgn_items",
                    "CREATE INDEX CONCURRENTLY dgn_orders_held ON dgn_orders(note, id)",
                ),
                async {
                    tokio::time::timeout(
                        std::time::Duration::from_secs(HELD_OPEN_SECONDS),
                        migrate(store, test_case.schema),
                    )
                    .await
                    .is_ok_and(|opened| opened.is_ok())
                },
            )
            .await;
            let valid = listed_names(store, POSTGRES_VALID_ORDER_INDEXES).await;
            close_store(other).await;
            close_test_store(fixture).await;
            assert_eq!(
                (
                    opened,
                    built,
                    valid.iter().map(String::as_str).collect::<Vec<_>>()
                ),
                (true, true, test_case.expected_valid.clone()),
                "{}",
                test_case.description
            );
        });
    }
}

#[test]
fn given_an_invalid_leftover_of_an_index_the_migration_creates_when_a_postgresql_store_opens_then_it_rebuilds_it()
 {
    let test_cases = [
        InvalidLeftoverTestCase {
            description: "a failed concurrent build left the keyed index invalid",
            own_schema: "orders_plain",
            leftover: &[
                "DROP INDEX dgn_orders_keyed",
                "INSERT INTO dgn_orders (id, note) VALUES (1, 'first'), (2, 'second')",
                "CREATE UNIQUE INDEX CONCURRENTLY dgn_orders_keyed ON dgn_orders((1))",
            ],
            expected_failed_statements: vec![2],
            expected_valid_before: vec!["dgn_orders_note"],
            expected_valid_after: vec!["dgn_orders_keyed", "dgn_orders_note"],
        },
        InvalidLeftoverTestCase {
            description: "a failed build left the concurrent note index invalid, in a schema whose name needs quoting",
            own_schema: "\"Orders_Mixed\"",
            leftover: &[
                "DROP INDEX dgn_orders_note",
                "INSERT INTO dgn_orders (id, note) VALUES (1, 'same'), (2, 'same')",
                "CREATE UNIQUE INDEX CONCURRENTLY dgn_orders_note ON dgn_orders(note)",
                "DELETE FROM dgn_orders WHERE id = 2",
            ],
            expected_failed_statements: vec![2],
            expected_valid_before: vec!["dgn_orders_keyed"],
            expected_valid_after: vec!["dgn_orders_keyed", "dgn_orders_note"],
        },
    ];
    for test_case in test_cases {
        run(async {
            let Some(fixture) = open_test_store(Backend::Postgres).await else {
                return;
            };
            let schema = test_case.own_schema;
            let created =
                run_outside_transaction(&fixture.store, &[&format!("CREATE SCHEMA {schema}")])
                    .await;
            let (_, test_schema) = fixture.postgres.as_ref().expect("a PostgreSQL fixture");
            let address = fixture.address.replace(
                &format!("search_path%3D{test_schema}"),
                &format!("search_path%3D{}", schema.replace('"', "%22")),
            );
            let own = open_store(&address)
                .await
                .expect("the store in its own schema");
            let store = &own;
            migrate(store, &NOTED_AND_KEYED)
                .await
                .expect("open the store");
            let failed = run_outside_transaction(store, test_case.leftover).await;
            let before = listed_names(store, POSTGRES_VALID_ORDER_INDEXES).await;
            let reopened = migrate(store, &NOTED_AND_KEYED).await.is_ok();
            let after = listed_names(store, POSTGRES_VALID_ORDER_INDEXES).await;
            close_store(own).await;
            close_test_store(fixture).await;
            assert_eq!(
                (
                    created,
                    failed,
                    before.iter().map(String::as_str).collect::<Vec<_>>(),
                    reopened,
                    after.iter().map(String::as_str).collect::<Vec<_>>()
                ),
                (
                    Vec::new(),
                    test_case.expected_failed_statements.clone(),
                    test_case.expected_valid_before.clone(),
                    true,
                    test_case.expected_valid_after.clone()
                ),
                "{}",
                test_case.description
            );
        });
    }
}

#[test]
fn given_an_index_of_the_same_name_in_a_later_schema_on_the_search_path_when_a_postgresql_store_opens_then_it_creates_its_own_and_leaves_that_one_alone()
 {
    let test_cases = [
        OtherSchemaIndexTestCase {
            description: "another store's keyed index in a schema after this store's",
            elsewhere: &[
                "CREATE SCHEMA elsewhere",
                "CREATE TABLE elsewhere.dgn_orders (id BIGINT PRIMARY KEY, note TEXT)",
                "CREATE INDEX dgn_orders_keyed ON elsewhere.dgn_orders(id, note)",
            ],
            expected_failed: vec![],
            expected_valid: vec!["dgn_orders_keyed", "dgn_orders_note"],
            expected_elsewhere: vec!["dgn_orders_keyed"],
        },
        OtherSchemaIndexTestCase {
            description: "another store's valid index named like one this store builds concurrently",
            elsewhere: &[
                "CREATE SCHEMA elsewhere",
                "CREATE TABLE elsewhere.dgn_orders (id BIGINT PRIMARY KEY, note TEXT)",
                "CREATE INDEX dgn_orders_note ON elsewhere.dgn_orders(note)",
            ],
            expected_failed: vec![],
            expected_valid: vec!["dgn_orders_keyed", "dgn_orders_note"],
            expected_elsewhere: vec!["dgn_orders_note"],
        },
        OtherSchemaIndexTestCase {
            description: "another store's invalid index named like one this store builds concurrently, which this store must not drop",
            elsewhere: &[
                "CREATE SCHEMA elsewhere",
                "CREATE TABLE elsewhere.dgn_orders (id BIGINT PRIMARY KEY, note TEXT)",
                "INSERT INTO elsewhere.dgn_orders (id, note) VALUES (1, 'same'), (2, 'same')",
                "CREATE UNIQUE INDEX CONCURRENTLY dgn_orders_note ON elsewhere.dgn_orders(note)",
            ],
            expected_failed: vec![3],
            expected_valid: vec!["dgn_orders_keyed", "dgn_orders_note"],
            expected_elsewhere: vec!["dgn_orders_note"],
        },
    ];
    for test_case in test_cases {
        run(async {
            let Some(fixture) = open_test_store(Backend::Postgres).await else {
                return;
            };
            let failed = run_outside_transaction(&fixture.store, test_case.elsewhere).await;
            let store = open_store(&format!("{}%2Celsewhere", fixture.address))
                .await
                .expect("the store with a later schema on its search path");
            let opened = migrate(&store, &NOTED_AND_KEYED).await.is_ok();
            let valid = listed_names(&store, POSTGRES_VALID_ORDER_INDEXES).await;
            let elsewhere = listed_names(&store, POSTGRES_ELSEWHERE_ORDER_INDEXES).await;
            close_store(store).await;
            close_test_store(fixture).await;
            assert_eq!(
                (
                    failed,
                    opened,
                    valid.iter().map(String::as_str).collect::<Vec<_>>(),
                    elsewhere.iter().map(String::as_str).collect::<Vec<_>>()
                ),
                (
                    test_case.expected_failed.clone(),
                    true,
                    test_case.expected_valid.clone(),
                    test_case.expected_elsewhere.clone()
                ),
                "{}",
                test_case.description
            );
        });
    }
}

#[test]
fn given_a_concurrent_build_that_fails_when_a_postgresql_store_migrates_then_an_open_succeeds_an_explicit_migration_fails_and_a_later_open_builds_it()
 {
    let test_cases = [
        FailedConcurrentBuildTestCase {
            description: "a unique index over duplicate notes",
            schema: &NOTED,
            blocking_rows: "INSERT INTO dgn_orders (id, note) VALUES (1, 'same'), (2, 'same')",
            clearing: "DELETE FROM dgn_orders WHERE id = 2",
            expected_valid_after_failure: vec![],
            expected_valid_after_retry: vec!["dgn_orders_note"],
        },
        FailedConcurrentBuildTestCase {
            description: "an index listed after the one that fails",
            schema: &NOTED_THEN_KEYED,
            blocking_rows: "INSERT INTO dgn_orders (id, note) VALUES (1, 'same'), (2, 'same')",
            clearing: "DELETE FROM dgn_orders WHERE id = 2",
            expected_valid_after_failure: vec!["dgn_orders_keyed_note"],
            expected_valid_after_retry: vec!["dgn_orders_keyed_note", "dgn_orders_note"],
        },
    ];
    for test_case in test_cases {
        run(async {
            let Some(fixture) = open_test_store(Backend::Postgres).await else {
                return;
            };
            let store = &fixture.store;
            migrate(store, &NEXT).await.expect("store before the index");
            let blocked = run_outside_transaction(store, &[test_case.blocking_rows]).await;
            let opened = migrate(store, test_case.schema).await.is_ok();
            let after_failure = listed_names(store, POSTGRES_VALID_ORDER_INDEXES).await;
            let applied = apply_migrations(store, test_case.schema).await.is_ok();
            let cleared = run_outside_transaction(store, &[test_case.clearing]).await;
            let reopened = migrate(store, test_case.schema).await.is_ok();
            let after_retry = listed_names(store, POSTGRES_VALID_ORDER_INDEXES).await;
            close_test_store(fixture).await;
            let names = |expected: &[&str]| -> Vec<String> {
                expected.iter().map(|name| (*name).to_owned()).collect()
            };
            assert_eq!(
                (
                    blocked,
                    opened,
                    after_failure,
                    applied,
                    cleared,
                    reopened,
                    after_retry
                ),
                (
                    Vec::new(),
                    true,
                    names(&test_case.expected_valid_after_failure),
                    false,
                    Vec::new(),
                    true,
                    names(&test_case.expected_valid_after_retry)
                ),
                "{}: an open that can't build the index still succeeds and builds the others, an explicit migration fails, and a later open builds it",
                test_case.description
            );
        });
    }
}

#[test]
fn given_many_servers_opening_one_new_postgresql_store_at_once_when_repeated_then_every_open_succeeds_and_builds_every_index()
 {
    let test_cases = [ConcurrentOpenersTestCase {
        description: "sixteen servers open a new store together, twenty times, with concurrent and open-statement indexes on one table",
        schema: &NOTED_AND_OPENED,
        openers: 16,
        rounds: 20,
        expected_valid: vec![
            "dgn_orders_keyed_note",
            "dgn_orders_note",
            "dgn_orders_opened",
        ],
    }];
    for test_case in test_cases {
        for round in 0..test_case.rounds {
            run(async {
                let Some(fixture) = open_test_store(Backend::Postgres).await else {
                    return;
                };
                let mut servers = Vec::new();
                for _ in 0..test_case.openers {
                    servers.push(open_store(&fixture.address).await.expect("a server"));
                }
                let opened = tokio::time::timeout(
                    std::time::Duration::from_secs(HELD_OPEN_SECONDS * 6),
                    futures_util::future::join_all(
                        servers
                            .iter()
                            .map(|server| migrate(server, test_case.schema)),
                    ),
                )
                .await
                .map(|opens| {
                    opens
                        .into_iter()
                        .filter_map(Result::err)
                        .map(|error| error.to_string())
                        .collect::<Vec<_>>()
                });
                migrate(&fixture.store, test_case.schema)
                    .await
                    .expect("a later open builds what is left");
                let valid = listed_names(&fixture.store, POSTGRES_VALID_ORDER_INDEXES).await;
                for server in servers {
                    close_store(server).await;
                }
                close_test_store(fixture).await;
                assert_eq!(
                    (opened, valid.iter().map(String::as_str).collect::<Vec<_>>()),
                    (Ok(Vec::new()), test_case.expected_valid.clone()),
                    "{}, round {round}",
                    test_case.description
                );
            });
        }
    }
}
