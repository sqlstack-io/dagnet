//! A shorter wait for the control database's answer, and a store whose database stops answering.

use std::time::Duration;

use crate::answer_deadline::test_types::SilencingProxy;
use crate::store_helpers::migrate_store;
use crate::store_helpers::open_test_store;
use crate::store_test_types::{Backend, TestStore};
use dagnet_store::store::models::ControlStore;
use dagnet_store::store::testing::with_answer_deadline;

/// The wait the store's setup gets, far longer than any setup statement takes, so a slow runner's migration is never held to the shorter wait a test checks.
const SETUP_ANSWER_DEADLINE: Duration = Duration::from_secs(60);

/// A migrated PostgreSQL store, and a store on the same database through a proxy that goes silent, without closing, once told to; `None` without PostgreSQL. Setup waits far longer than any setup statement takes, whatever wait the test set.
pub(crate) async fn silenceable_store() -> Option<(TestStore, ControlStore, SilencingProxy)> {
    let (fixture, proxy) = with_answer_deadline(SETUP_ANSWER_DEADLINE, async {
        let fixture = open_test_store(Backend::Postgres).await?;
        migrate_store(&fixture.store).await.expect("migrate");
        let proxy = silencing_proxy(&fixture.store).await;
        Some((fixture, proxy))
    })
    .await?;
    let silenceable = ControlStore::Postgres(dagnet_store::store::models::PostgresStore {
        pool: proxy.pool.clone(),
        host: crate::store_helpers::HOST,
    });
    Some((fixture, silenceable, proxy))
}
pub(crate) async fn silencing_proxy(store: &ControlStore) -> SilencingProxy {
    let ControlStore::Postgres(dagnet_store::store::models::PostgresStore { pool, .. }) = store
    else {
        panic!("PostgreSQL fixture")
    };
    let options = pool.connect_options().as_ref().clone();
    let upstream = (options.get_host().to_owned(), options.get_port());
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
        .await
        .expect("proxy socket");
    let port = listener.local_addr().expect("proxy address").port();
    let (silence, silenced) = tokio::sync::watch::channel(false);
    let task = tokio::spawn(async move {
        let mut connections = tokio::task::JoinSet::new();
        for _ in 0..10_000 {
            let (mut downstream, _) = listener.accept().await.expect("accept database connection");
            let upstream = upstream.clone();
            let mut silenced = silenced.clone();
            connections.spawn(async move {
                let mut upstream = tokio::net::TcpStream::connect(upstream)
                    .await
                    .expect("connect real PostgreSQL");
                tokio::select! {
                    _ = tokio::io::copy_bidirectional(&mut downstream, &mut upstream) => {},
                    _ = async { silenced.wait_for(|silent| *silent).await.is_ok() } => std::future::pending::<()>().await,
                }
            });
        }
        panic!("silencing proxy exhausted bounded connection events");
    });
    let pool = sqlx_postgres::PgPoolOptions::new()
        .max_connections(1)
        .connect_with(
            options
                .host("127.0.0.1")
                .port(port)
                .ssl_mode(sqlx_postgres::PgSslMode::Disable),
        )
        .await
        .expect("connect through silencing proxy");
    SilencingProxy {
        pool,
        silence,
        task,
    }
}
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
