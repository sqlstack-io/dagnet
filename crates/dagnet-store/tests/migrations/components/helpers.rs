//! Statements a migration test runs on a PostgreSQL store outside any transaction, as an interrupted concurrent index build does.

use dagnet_store::store::models::ControlStore;

/// Run each statement on its own outside a transaction and return the positions of those that failed; a SQLite store runs none.
pub(crate) async fn run_outside_transaction(
    store: &ControlStore,
    statements: &[&str],
) -> Vec<usize> {
    let ControlStore::Postgres(postgres) = store else {
        return Vec::new();
    };
    let mut failed: Vec<usize> = Vec::new();
    for (position, statement) in statements.iter().enumerate() {
        let outcome = sqlx_core::query::query(statement)
            .execute(&postgres.pool)
            .await;
        failed.extend(outcome.err().map(|_| position));
    }
    failed
}

/// The names `list` returns, sorted.
pub(crate) async fn listed_names(store: &ControlStore, list: &str) -> Vec<String> {
    let transaction = dagnet_store::store::main::begin::begin(
        store,
        dagnet_store::store::models::TransactionMode::Read,
    )
    .await
    .expect("begin read");
    let (transaction, rows) = dagnet_store::store::main::query::query(transaction, list, vec![])
        .await
        .expect("list");
    dagnet_store::store::main::commit::commit(transaction)
        .await
        .expect("close read");
    let mut names: Vec<String> = rows
        .iter()
        .map(|row| row["name"].as_str().unwrap_or_default().to_owned())
        .collect();
    names.sort();
    names
}

/// `during`'s result, awaited while another session holds `statement` in an open transaction; `{key}` in it is the lock a concurrent index build takes. A SQLite store holds nothing.
pub(crate) async fn while_held<T>(
    store: &ControlStore,
    statement: &str,
    during: impl std::future::Future<Output = T>,
) -> T {
    let ControlStore::Postgres(postgres) = store else {
        return during.await;
    };
    let (class, object) = postgres.host.writer_lock;
    let key: i64 = (i64::from(class) << 32) | i64::from(object.cast_unsigned());
    let mut holder = postgres.pool.begin().await.expect("begin holder");
    sqlx_core::query::query(&statement.replace("{key}", &key.to_string()))
        .execute(&mut *holder)
        .await
        .expect("hold");
    let result = during.await;
    holder.commit().await.expect("release");
    result
}

/// `during`'s result, awaited while another server's `build` (a `CREATE INDEX CONCURRENTLY`) waits mid-build for an older transaction that holds a snapshot of `snapshot`; whether the build then finished. A SQLite store builds nothing.
pub(crate) async fn while_building<T>(
    (store, other): (&ControlStore, &ControlStore),
    (snapshot, build): (&str, &'static str),
    during: impl std::future::Future<Output = T>,
) -> (T, bool) {
    let (ControlStore::Postgres(postgres), ControlStore::Postgres(other)) = (store, other) else {
        return (during.await, true);
    };
    let mut older = other
        .pool
        .begin()
        .await
        .expect("begin the older transaction");
    for statement in ["SET TRANSACTION ISOLATION LEVEL REPEATABLE READ", snapshot] {
        sqlx_core::query::query(statement)
            .execute(&mut *older)
            .await
            .expect("hold a snapshot");
    }
    let pool = other.pool.clone();
    let builder = tokio::spawn(async move { sqlx_core::query::query(build).execute(&pool).await });
    let wait: String = WAIT_FOR_BUILD.replace("{build}", build);
    let waiting = sqlx_core::query::query(&wait).execute(&postgres.pool);
    tokio::time::timeout(std::time::Duration::from_secs(10), waiting)
        .await
        .expect("the build waits for the older transaction")
        .expect("read the build's wait");
    let result = during.await;
    older.commit().await.expect("end the older transaction");
    let built = builder.await.expect("build task").is_ok();
    (result, built)
}

/// Returns once a session running `{build}` waits on a lock, as a concurrent index build waits for older transactions.
const WAIT_FOR_BUILD: &str = "DO $$ BEGIN WHILE NOT EXISTS (SELECT 1 FROM pg_stat_activity \
    WHERE query = '{build}' AND wait_event_type = 'Lock') LOOP PERFORM pg_sleep(0.05); PERFORM pg_stat_clear_snapshot(); END LOOP; END $$";
