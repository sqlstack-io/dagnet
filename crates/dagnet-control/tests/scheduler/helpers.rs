//! Contention and expiry exercise scheduler ownership against real databases, not fake clocks.

use crate::store_helpers::{close_store, close_test_store, open_test_store};
use crate::store_helpers::{migrate_store, open_store};
use crate::store_test_types::Backend;
use dagnet_control::scheduler::constants::RENEW_INTERVAL_SECONDS;
pub(crate) use dagnet_control::scheduler::main::acquire_lease::acquire_lease;
use dagnet_control::scheduler::main::check_lease::check_lease;
use dagnet_control::scheduler::main::renew_lease::renew_lease;
use dagnet_store::store::errors::ControlError;
use dagnet_store::store::main::begin::begin;
use dagnet_store::store::models::ControlStore;
use dagnet_store::store::models::TransactionMode;
use uuid::Uuid;
pub(crate) async fn leadership_contract(backend: Backend) -> Option<i64> {
    let test_store = open_test_store(backend).await?;
    let store = &test_store.store;
    migrate_store(store)
        .await
        .expect("migrate leadership store");
    let second = open_store(&test_store.address).await.expect("second store");
    let (first, other) = tokio::join!(
        acquire_lease(store, (Uuid::now_v7(), None)),
        acquire_lease(&second, (Uuid::now_v7(), None))
    );
    let first = first.expect("first contender completes");
    let other = other.expect("second contender completes");
    assert_ne!(
        first.is_some(),
        other.is_some(),
        "exactly one concurrent contender is elected"
    );
    let lease = first.or(other).expect("one elected holder");
    let renewed = renew_lease(&second, &lease)
        .await
        .expect("live epoch renews");
    assert_eq!(renewed.epoch, lease.epoch);
    assert!(renewed.expires_at >= lease.expires_at);
    assert!(
        acquire_lease(store, (lease.holder, None))
            .await
            .expect("duplicate acquisition completes")
            .is_none()
    );
    let mut forged = lease.clone();
    forged.holder = Uuid::now_v7();
    assert!(matches!(
        renew_lease(store, &forged).await,
        Err(ControlError::Fenced(_))
    ));
    expire_lease(store).await;
    assert!(
        matches!(
            renew_lease(store, &lease).await,
            Err(ControlError::Fenced(_))
        ),
        "even an uncontested expired holder must reacquire a new epoch"
    );
    let successor = acquire_lease(&second, (Uuid::now_v7(), None))
        .await
        .expect("acquire expired lease")
        .expect("successor elected");
    assert!(matches!(
        renew_lease(store, &lease).await,
        Err(ControlError::Fenced(_))
    ));
    renew_lease(store, &successor)
        .await
        .expect("successor owns the current fence");
    let epoch = successor.epoch;
    close_store(second).await;
    close_test_store(test_store).await;
    Some(epoch)
}
/// A scheduler on `backend` renewing its lease every renewal interval while another transaction holds the writer lock for `hold`: whether each renewal succeeded within that interval, and whether the scheduler still leads once the writer commits; `None` without the backend.
pub(crate) async fn renewals_while_writer_held(
    backend: Backend,
    hold: std::time::Duration,
) -> Option<(Vec<bool>, bool)> {
    let test_store = open_test_store(backend).await?;
    let store = &test_store.store;
    migrate_store(store).await.expect("migrate");
    let lease = acquire_lease(store, (Uuid::now_v7(), None))
        .await
        .expect("elect")
        .expect("leader");
    let interval = std::time::Duration::from_secs(RENEW_INTERVAL_SECONDS);
    let writer = hold_writer(store).await;
    let renewals = async {
        let mut renewed: Vec<bool> = Vec::new();
        for _ in 0..hold.as_secs().div_ceil(RENEW_INTERVAL_SECONDS) {
            tokio::time::sleep(interval).await;
            renewed.push(matches!(
                tokio::time::timeout(interval, renew_lease(store, &lease)).await,
                Ok(Ok(_))
            ));
        }
        renewed
    };
    let release = async {
        tokio::time::sleep(hold).await;
        release_writer(writer).await;
    };
    let (renewed, ()) = tokio::join!(Box::pin(renewals), Box::pin(release));
    let leads = check_lease(
        begin(store, TransactionMode::Write).await.expect("begin"),
        &lease,
        dagnet_store::store::models::LeaseStep {
            name: "checking the lease",
            run_id: None,
        },
    )
    .await
    .map(drop)
    .is_ok();
    close_test_store(test_store).await;
    Some((renewed, leads))
}

/// A scheduler on `backend` renewing its lease while another session holds the lease row, as a standby's takeover attempt does until its transaction ends: whether that renewal fails as an outage the scheduler waits out rather than one that stops the server, and whether the next renewal succeeds once the row is free; `None` without the backend.
pub(crate) async fn renewal_while_lease_row_held(backend: Backend) -> Option<(bool, bool)> {
    use dagnet_store::causes::main::control_outage::control_outage;

    let test_store = open_test_store(backend).await?;
    let store = &test_store.store;
    migrate_store(store).await.expect("migrate");
    let lease = acquire_lease(store, (Uuid::now_v7(), None))
        .await
        .expect("elect")
        .expect("leader");
    let ControlStore::Postgres(pool) = store else {
        unreachable!()
    };
    let mut holder = pool.begin().await.expect("another session begins");
    sqlx_core::query::query(
        "SELECT holder FROM dgn_scheduler_lease WHERE name='scheduler' FOR UPDATE",
    )
    .execute(&mut *holder)
    .await
    .expect("another session holds the lease row");
    let outage = renew_lease(store, &lease)
        .await
        .err()
        .is_some_and(|error| control_outage(&error));
    holder.commit().await.expect("the other session commits");
    let renewed = renew_lease(store, &lease).await.is_ok();
    close_test_store(test_store).await;
    Some((outage, renewed))
}
pub(crate) async fn expire_lease(store: &ControlStore) {
    let ControlStore::Postgres(dagnet_store::store::models::PostgresStore { pool, .. }) = store
    else {
        let ControlStore::Sqlite(path) = store else {
            unreachable!()
        };
        rusqlite::Connection::open(path)
            .expect("open lease expiry connection")
            .execute_batch(
                "UPDATE dgn_scheduler_lease SET expires_at='2000-01-01T00:00:00.000000Z'",
            )
            .expect("expire SQLite scheduler lease");
        return;
    };
    sqlx_core::query::query(
        "UPDATE dgn_scheduler_lease SET expires_at='2000-01-01T00:00:00.000000Z'",
    )
    .execute(pool)
    .await
    .expect("expire PostgreSQL scheduler lease");
}
use dagnet_store::store::{
    models::{Connection, PostgresSession},
    testing::writer_fault,
};
/// Inject contention at the PostgreSQL session layer without opening a control write operation.
pub(crate) async fn hold_writer(store: &ControlStore) -> PostgresSession {
    let Connection::Postgres(session) = writer_fault(store).await else {
        panic!("expected a PostgreSQL session");
    };
    session
        .turn
        .as_ref()
        .expect("writer gate")
        .holder
        .locked
        .set(std::time::Instant::now())
        .expect("report the fault to health");
    session
}

/// Release the injected locks before returning the gate to waiting writers.
pub(crate) async fn release_writer(mut session: PostgresSession) {
    session
        .transaction
        .take()
        .expect("transaction")
        .commit()
        .await
        .expect("release locks");
}

tokio::task_local! {
    static LOG: std::cell::RefCell<Vec<String>>;
}

pub(crate) fn logging_store(store: &ControlStore) -> ControlStore {
    let mut store = store.clone();
    let log = |line: &str| {
        let _ = LOG.try_with(|messages| messages.borrow_mut().push(line.to_owned()));
    };
    let ControlStore::Postgres(postgres) = &mut store else {
        let ControlStore::Sqlite(sqlite) = &mut store else {
            unreachable!()
        };
        sqlite.host.log_line = log;
        return store;
    };
    postgres.host.log_line = log;
    store
}

pub(crate) async fn with_server_log<T>(future: impl Future<Output = T>) -> (T, Vec<String>) {
    LOG.scope(Default::default(), async {
        (future.await, LOG.with(std::cell::RefCell::take))
    })
    .await
}

pub(crate) async fn lock_row(
    store: &ControlStore,
) -> Option<sqlx_core::transaction::Transaction<'static, sqlx_postgres::Postgres>> {
    let ControlStore::Postgres(postgres) = store else {
        return None;
    };
    let mut transaction = postgres.pool.begin().await.expect("row lock session");
    sqlx_core::query::query("SELECT 1 FROM dgn_scheduler_lease WHERE name='scheduler' FOR UPDATE")
        .execute(&mut *transaction)
        .await
        .expect("lock the lease row");
    Some(transaction)
}
