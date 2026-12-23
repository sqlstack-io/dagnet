//! Indexes a PostgreSQL store builds without blocking writes, outside any transaction and one opener at a time.

use sqlx_core::connection::Connection as _;

use crate::store::_helpers::postgres_pool::{answer_deadline, within};
use crate::store::constants::{INDEX_STATE, LONG_TRANSACTION_TIMEOUT};
use crate::store::errors::ControlError;
use crate::store::models::{ControlStore, TransactionMode};

/// Build each `(name, statement)` index a PostgreSQL store lacks, in order, on a session taken out of the pool and held to the migration limit. One opener builds at a time: it holds a session advisory lock derived from the host's writer lock, and an opener that can't take it leaves the builds to the holder. A valid index is left alone without touching its table, and an invalid one, which only an interrupted build leaves since builds hold the lock, is dropped and built again. A SQLite store has nothing to build here.
pub async fn build_concurrent_indexes(
    store: &ControlStore,
    builds: &[(String, String)],
) -> Result<(), ControlError> {
    let ControlStore::Postgres(postgres) = store else {
        return Ok(());
    };
    if builds.is_empty() {
        return Ok(());
    }
    let deadline = answer_deadline(TransactionMode::Migrate);
    let mut session = within(deadline, postgres.pool.acquire()).await?.detach();
    let limit = format!(
        "SET statement_timeout = {}",
        LONG_TRANSACTION_TIMEOUT.as_millis()
    );
    within(
        deadline,
        sqlx_core::query::query(&limit).execute(&mut session),
    )
    .await?;
    let (class, object) = postgres.host.writer_lock;
    let key: i64 = (i64::from(class) << 32) | i64::from(object.cast_unsigned());
    let locked: bool = within(
        deadline,
        sqlx_core::query_scalar::query_scalar("SELECT pg_try_advisory_lock($1)")
            .bind(key)
            .fetch_one(&mut session),
    )
    .await?;
    for (name, build) in builds.iter().filter(|_| locked) {
        let valid: Option<bool> = within(
            deadline,
            sqlx_core::query_scalar::query_scalar(INDEX_STATE)
                .bind(name)
                .fetch_optional(&mut session),
        )
        .await?;
        let steps: Vec<String> = match valid {
            Some(true) => Vec::new(),
            Some(false) => vec![
                format!("DROP INDEX CONCURRENTLY IF EXISTS {name}"),
                build.clone(),
            ],
            None => vec![build.clone()],
        };
        for step in steps {
            within(
                deadline,
                sqlx_core::query::query(&step).execute(&mut session),
            )
            .await?;
        }
    }
    within(deadline, session.close()).await
}
