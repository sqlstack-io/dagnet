use dagnet_store::store::main::begin::begin;
use dagnet_store::store::main::commit::commit;
use dagnet_store::store::main::query::query;
use dagnet_store::store::models::{ControlStore, TransactionMode};

/// Committed security facts; every authority change writes exactly one in its own transaction.
pub(crate) async fn security_event_count(
    store: &ControlStore,
) -> Result<u64, dagnet_store::store::errors::ControlError> {
    let (transaction, rows) = query(
        begin(store, TransactionMode::Read).await?,
        "SELECT COUNT(*) AS revision FROM dgn_security_audit",
        vec![],
    )
    .await?;
    commit(transaction).await?;
    rows.first()
        .and_then(|row| row.get("revision"))
        .and_then(serde_json::Value::as_u64)
        .ok_or_else(|| {
            dagnet_store::store::errors::ControlError::Schema(
                "security event count is invalid".into(),
            )
        })
}
