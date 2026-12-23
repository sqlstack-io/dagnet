//! The indexes PostgreSQL builds without blocking writes, on a session of their own once an open's transaction commits.

use sqlx_core::connection::Connection as _;

use crate::migrations::_helpers::schema_text::{render, statements};
use crate::migrations::models::Schema;
use crate::store::constants::LONG_TRANSACTION_TIMEOUT;
use crate::store::errors::ControlError;
use crate::store::models::ControlStore;

/// The forms a concurrent index statement takes, each with the form PostgreSQL builds it in.
const CONCURRENT_FORMS: [(&str, &str); 2] = [
    (
        "CREATE INDEX IF NOT EXISTS ",
        "CREATE INDEX CONCURRENTLY IF NOT EXISTS ",
    ),
    (
        "CREATE UNIQUE INDEX IF NOT EXISTS ",
        "CREATE UNIQUE INDEX CONCURRENTLY IF NOT EXISTS ",
    ),
];

/// Whether the index named `$1` is one an interrupted build left invalid and no session is building now.
const INVALID_LEFTOVER: &str = "SELECT 1 FROM pg_index i WHERE i.indexrelid = to_regclass($1) \
     AND NOT i.indisvalid AND NOT EXISTS (SELECT 1 FROM pg_stat_progress_create_index p \
     WHERE p.index_relid = i.indexrelid)";

/// Build each component's concurrent indexes a PostgreSQL store lacks, in order, on a session taken out of the pool and held to the migration limit, first dropping one an interrupted build left invalid; a SQLite store built them in the open's transaction.
pub(crate) async fn build_concurrently(
    store: &ControlStore,
    schema: &Schema<'_>,
) -> Result<(), ControlError> {
    let ControlStore::Postgres(postgres) = store else {
        return Ok(());
    };
    let builds: Vec<(String, String)> = schema
        .components
        .iter()
        .flat_map(|component| statements(component.concurrent_indexes))
        .map(|statement| concurrent_build(&render(schema, store, statement)))
        .collect::<Result<_, _>>()?;
    if builds.is_empty() {
        return Ok(());
    }
    let mut session = postgres.pool.acquire().await?.detach();
    let limit = format!(
        "SET statement_timeout = {}",
        LONG_TRANSACTION_TIMEOUT.as_millis()
    );
    sqlx_core::query::query(&limit)
        .execute(&mut session)
        .await?;
    for (name, build) in builds {
        let leftover = sqlx_core::query::query(INVALID_LEFTOVER)
            .bind(&name)
            .fetch_optional(&mut session)
            .await?;
        if leftover.is_some() {
            let drop = format!("DROP INDEX CONCURRENTLY IF EXISTS {name}");
            sqlx_core::query::query(&drop).execute(&mut session).await?;
        }
        sqlx_core::query::query(&build)
            .execute(&mut session)
            .await?;
    }
    Ok(session.close().await?)
}

/// The index a concurrent statement names and the statement PostgreSQL builds it with, or why the statement is not one.
fn concurrent_build(statement: &str) -> Result<(String, String), ControlError> {
    for (written, built) in CONCURRENT_FORMS {
        if let Some(rest) = statement.strip_prefix(written) {
            let name: &str = rest.split_whitespace().next().unwrap_or_default();
            return Ok((name.to_owned(), format!("{built}{rest}")));
        }
    }
    Err(ControlError::Schema(format!(
        "a concurrent index is written as `CREATE [UNIQUE] INDEX IF NOT EXISTS <name> ON ...`, not `{statement}`"
    )))
}
