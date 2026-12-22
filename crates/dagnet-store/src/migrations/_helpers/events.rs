//! The control host needs the event table and its indexes, not a second projection of runs.
use crate::store::{errors::ControlError, main::query::query, models::ControlTransaction};
use dagnet_history::execution_history::constants::{POSTGRES_SCHEMA, SQLITE_SCHEMA};
use std::pin::Pin;

/// SQLite decodes JSON by declared type. Serialized writes put each invocation in storage order.
pub(crate) fn statements(postgres: bool) -> Vec<String> {
    let schema = if postgres {
        POSTGRES_SCHEMA
    } else {
        SQLITE_SCHEMA
    };
    let mut statements: Vec<String> = schema
        .iter()
        .filter(|sql| sql.contains("lifecycle_event_log"))
        .map(|sql| {
            if postgres {
                (*sql).into()
            } else {
                sql.replace("lifecycle_event_log", "{prefix}lifecycle_event_log")
                    .replace("payload_json TEXT", "payload_json JSON")
            }
        })
        .collect();
    let payload = if postgres {
        "payload_json::jsonb"
    } else {
        "payload_json"
    };
    statements.push(format!("CREATE VIEW {{prefix}}recall_events AS SELECT storage_id, storage_id AS invocation_sequence, event_id, producer, event_type, occurred_at, invocation_id, run_id, {payload} AS payload FROM {{prefix}}lifecycle_event_log"));
    statements
}

pub(crate) fn install(
    mut tx: ControlTransaction,
) -> Pin<Box<dyn Future<Output = Result<ControlTransaction, ControlError>> + Send>> {
    Box::pin(async move {
        for sql in statements(tx.is_postgres()) {
            (tx, _) = query(tx, &sql, vec![]).await?;
        }
        Ok(tx)
    })
}
