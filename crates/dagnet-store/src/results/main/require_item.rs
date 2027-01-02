//! Fence item writes inside the transaction that publishes them.
use crate::results::models::ItemClaim;
use crate::store::errors::ControlError;
use crate::store::main::query::query;
use crate::store::models::{ControlTransaction, Parameter as P, TransactionMode};

/// Neither a former worker nor the current worker after cancellation can publish an item.
pub async fn require_item(
    tx: ControlTransaction,
    claim: &ItemClaim,
) -> Result<ControlTransaction, ControlError> {
    if !matches!(tx.mode, TransactionMode::Write | TransactionMode::Publish) {
        return Err(ControlError::Invalid(
            "item publication requires a writer".into(),
        ));
    }
    let now = tx.now;
    let (tx, rows) = query(tx, "SELECT a.attempt FROM {prefix}node_attempts a \
        JOIN {prefix}runs r ON r.run_id=a.run_id \
        JOIN {prefix}sandbox_worker_sessions s ON s.session_id=a.worker_session_id \
        WHERE a.claim_id=$1 AND a.event_kind='claim' AND a.worker_session_id=$2 \
        AND a.run_id=$3 AND a.node_key=$4 AND a.expires_at>$5 AND s.expires_at>$5 \
        AND r.status='running' AND r.cancel_requested_at IS NULL \
        AND NOT EXISTS (SELECT 1 FROM {prefix}node_attempts f WHERE f.claim_id=a.claim_id AND f.event_kind='finish')",
        vec![P::Id(claim.claim_id), P::Id(claim.worker_session_id), P::Id(claim.run_id), P::Text(claim.node_key.clone()), P::Time(now)]).await?;
    if rows.is_empty() {
        return Err(ControlError::Invalid("item claim is no longer live".into()));
    }
    Ok(tx)
}
