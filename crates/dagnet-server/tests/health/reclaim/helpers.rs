use crate::location_helpers::create_location;
use dagnet_store::store::{
    main::{begin::begin, commit::commit, query::query},
    models::{ControlStore, Parameter, TransactionMode},
};
use uuid::Uuid;

pub(crate) async fn seed_instances(store: &ControlStore) {
    let location = create_location(store, "orders", "test-admin")
        .await
        .expect("location");
    let mut transaction = begin(store, TransactionMode::Write).await.expect("begin");
    let now = transaction.now;
    for index in 0..48 {
        (transaction, _) = query(
            transaction,
            "INSERT INTO dgn_location_instances (instance_id, location_id, target, last_seen_at, health_json) \
             VALUES ($1, $2, 'development', $3, $4)",
            vec![
                Parameter::Id(Uuid::now_v7()),
                Parameter::Id(location),
                Parameter::Time(now - chrono::Duration::days(index * 10)),
                Parameter::Json(serde_json::json!({"note": "x".repeat(128 * 1024)})),
            ],
        )
        .await
        .expect("record instance");
    }
    commit(transaction).await.expect("seed");
}

pub(crate) fn set_auto_vacuum(store: &ControlStore, mode: &str) {
    let ControlStore::Sqlite(path) = store else {
        panic!("SQLite store");
    };
    rusqlite::Connection::open(&**path)
        .expect("open")
        .execute_batch(&format!("PRAGMA auto_vacuum={mode}; VACUUM"))
        .expect("auto-vacuum mode");
}

pub(crate) fn pages(store: &ControlStore) -> (i64, i64, i64) {
    let ControlStore::Sqlite(path) = store else {
        panic!("SQLite store");
    };
    let connection = rusqlite::Connection::open(&**path).expect("open");
    let pragma = |name: &str| -> i64 {
        connection
            .query_row(&format!("PRAGMA {name}"), [], |row| row.get(0))
            .expect("pragma")
    };
    (
        pragma("page_count"),
        connection
            .query_row("SELECT COUNT(*) FROM dgn_location_instances", [], |row| {
                row.get(0)
            })
            .expect("remaining instances"),
        pragma("auto_vacuum"),
    )
}
