//! Append the decision and all its reads under the caller's writer lock.
use crate::results::_helpers::receipt::{consumption, receipt_id, record};
use crate::results::models::ResultReceipt;
use crate::store::errors::ControlError;
use crate::store::main::query::query;
use crate::store::models::{ControlTransaction, Parameter, TransactionMode};

/// The receipt ID covers the ordered read map too. A replay cannot add or omit a read.
pub async fn append_result(
    tx: ControlTransaction,
    result: &ResultReceipt,
) -> Result<(ControlTransaction, bool), ControlError> {
    if !matches!(tx.mode, TransactionMode::Write | TransactionMode::Publish) {
        return Err(ControlError::Invalid("result requires a writer".into()));
    }
    let event = receipt_id(result);
    let (tx, existing) = query(
        tx,
        "SELECT event_id FROM {prefix}node_results WHERE execution_id=$1",
        vec![Parameter::Id(result.execution_id)],
    )
    .await?;
    if let Some(row) = existing.first() {
        if row["event_id"] != event.to_string() {
            return Err(ControlError::Invalid(
                "conflicting result for execution".into(),
            ));
        }
        return Ok((tx, false));
    }
    let (tx, hash) = record(tx, result, event).await?;
    Ok((consumption(tx, result, (event, hash)).await?, true))
}
