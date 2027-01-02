//! Append the terminal fact in the same transaction as result publication.
use crate::results::main::require_item::require_item;
use crate::results::models::ItemClaim;
use crate::store::errors::ControlError;
use crate::store::main::query::query;
use crate::store::models::{ControlTransaction, Parameter as P};

/// A finish copies its identity from the claim, never from the reported result.
pub async fn finish_item(
    tx: ControlTransaction,
    claim: &ItemClaim,
    success: bool,
) -> Result<ControlTransaction, ControlError> {
    let tx = require_item(tx, claim).await?;
    let now = tx.now;
    let outcome = if success { "success" } else { "failed" };
    let (tx, _) = query(tx, "INSERT INTO {prefix}node_attempts \
        (run_id,node_key,attempt,claim_id,worker_session_id,event_kind,recorded_at,expires_at,outcome) \
        SELECT run_id,node_key,attempt,claim_id,worker_session_id,'finish',$2,expires_at,$3 \
        FROM {prefix}node_attempts WHERE claim_id=$1 AND event_kind='claim'",
        vec![P::Id(claim.claim_id), P::Time(now), P::Text(outcome.into())]).await?;
    Ok(tx)
}
