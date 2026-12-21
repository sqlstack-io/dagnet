//! Real-database setup shared by storage, scheduling, and queue contracts.

use uuid::Uuid;

use crate::store_test_types::{Backend, TestStore};

use dagnet_store::migrations::{
    main::migrate::migrate,
    models::{Component, Schema},
};
use dagnet_store::store::{
    errors::ControlError,
    main::open_store_with::open_store_with,
    models::{ControlStore, ResolvedChanges, StoreHost},
};
pub(crate) const HOST: StoreHost = StoreHost {
    prefix: "dgn_",
    writer_lock: (i32::from_be_bytes(*b"dgn_"), 1),
    resolve: |transaction, _| {
        Box::pin(async move { Ok((transaction, ResolvedChanges::default())) })
    },
    log_long_hold: |_, _, _| {},
    stop_over_budget: |_| true,
    log_line: |_| {},
};

pub(crate) const SCHEMA: Schema<'static> = Schema {
    prefix: HOST.prefix,
    baseline_version: 1,
    sqlite_baseline_checksums: &[],
    postgres_baseline_checksums: &[],
    migrations: &[],
    components: &[Component {
        name: "core",
        schema: include_str!("core.sql"),
        indexes: "",
        migrations: &[],
        leading_statements: |_| Vec::new(),
    }],
    recreate_views: |transaction| Box::pin(async move { Ok(transaction) }),
    postgres_open_statements: &[],
};

pub(crate) async fn open_store(url: &str) -> Result<ControlStore, ControlError> {
    open_store_with(url, HOST).await
}

pub(crate) async fn migrate_store(store: &ControlStore) -> Result<(), ControlError> {
    migrate(store, &SCHEMA).await
}

const TEST_STACK_BYTES: usize = 8 * 1024 * 1024;

/// `future` on a runtime of its own. Boxed first, so a large test future is not copied into each frame below it, which overflows the test thread's stack in an unoptimised build.
pub(crate) fn run<T>(future: impl std::future::Future<Output = T>) -> T {
    block_on(Box::pin(future))
}

/// `future` polled on a stack of `TEST_STACK_BYTES`.
fn block_on<T>(future: impl std::future::Future<Output = T>) -> T {
    stacker::grow(TEST_STACK_BYTES, || {
        tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .expect("create control-store test runtime")
            .block_on(future)
    })
}

pub(crate) async fn open_test_store(backend: Backend) -> Option<TestStore> {
    let Backend::Postgres = backend else {
        let directory = tempfile::tempdir().expect("create isolated SQLite directory");
        let address: String = directory
            .path()
            .join("control.sqlite3")
            .to_str()
            .expect("UTF-8 test path")
            .to_owned();
        let store = open_store(&address)
            .await
            .expect("open isolated SQLite store");
        return Some(TestStore {
            store,
            directory: Some(directory),
            postgres: None,
            address,
        });
    };
    let url = std::env::var("DAGNET_TEST_CONTROL_POSTGRES_URL").ok()?;
    let mut isolated_url = reqwest::Url::parse(&url).expect("test PostgreSQL URL");
    assert!(
        !isolated_url
            .query_pairs()
            .any(|(key, _)| matches!(key.as_ref(), "dbname" | "user" | "password" | "options")),
        "put the test database and credentials in the URL path and authority; tests reserve options for schema isolation"
    );
    let admin = sqlx_postgres::PgPool::connect(&url)
        .await
        .expect("connect to test PostgreSQL");
    let schema = format!("dgn_test_{}", Uuid::now_v7().simple());
    // Writer advisory locks are database-wide, so schemas alone do not isolate contracts.
    // The collation ignores case and punctuation first, as most servers' en_US does, so no read may rely on byte order unasked.
    sqlx_core::query::query(&format!(
        "CREATE DATABASE {schema} TEMPLATE template0 LOCALE_PROVIDER icu ICU_LOCALE 'en-US-u-ka-shifted'"
    ))
        .execute(&admin)
        .await
        .expect("create isolated test database");
    isolated_url.set_path(&schema);
    let url = isolated_url.as_str();
    let setup = sqlx_postgres::PgPool::connect(url)
        .await
        .expect("connect to isolated test database");
    sqlx_core::query::query(&format!("CREATE SCHEMA {schema}"))
        .execute(&setup)
        .await
        .expect("create isolated test schema");
    setup.close().await;
    let separator = ['?', '&'][usize::from(url.contains('?'))];
    let address: String = format!("{url}{separator}options=-csearch_path%3D{schema}");
    let store = open_store(&address)
        .await
        .expect("open isolated PostgreSQL store");
    Some(TestStore {
        store,
        directory: None,
        postgres: Some((admin, schema)),
        address,
    })
}

pub(crate) async fn close_test_store(test_store: TestStore) {
    close_store(test_store.store).await;
    let Some((admin, schema)) = test_store.postgres else {
        return;
    };
    // A stopped API's change listener can still hold a session; FORCE ends it instead of failing.
    sqlx_core::query::query(&format!("DROP DATABASE {schema} WITH (FORCE)"))
        .execute(&admin)
        .await
        .expect("remove isolated test database");
    admin.close().await;
    drop(test_store.directory);
}

pub(crate) async fn close_store(store: ControlStore) {
    let ControlStore::Postgres(dagnet_store::store::models::PostgresStore { pool, .. }) = store
    else {
        return;
    };
    pool.close().await;
}
