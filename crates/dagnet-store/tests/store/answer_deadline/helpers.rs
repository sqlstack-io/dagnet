use dagnet_store::store::models::ControlStore;

pub(crate) async fn notify_change(store: &ControlStore, payload: &str) {
    let ControlStore::Postgres(dagnet_store::store::models::PostgresStore { pool, .. }) = store
    else {
        panic!("PostgreSQL fixture")
    };
    sqlx_core::query::query("SELECT pg_notify('dgn_changes_' || md5(current_schema()), $1)")
        .bind(payload)
        .execute(pool)
        .await
        .expect("notify a change");
}
