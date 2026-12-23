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
