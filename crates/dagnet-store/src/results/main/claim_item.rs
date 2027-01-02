//! Reserve one expanded item under the store writer lock, never replacing an attempt.
use crate::results::models::ItemClaim;
use crate::store::errors::ControlError;
use crate::store::main::query::query;
use crate::store::models::{ControlTransaction, Parameter as P, TransactionMode};
use chrono::{DateTime, Utc};
use uuid::Uuid;

/// The caller supplies a pinned template's limit and an already expanded key, not worker input.
pub async fn claim_item(
    tx: ControlTransaction,
    (run_id, node_key): (Uuid, &str),
    (session, expires): (Uuid, DateTime<Utc>),
    max_parallel: i64,
) -> Result<(ControlTransaction, Option<ItemClaim>), ControlError> {
    let Some((template, item)) = node_key.strip_suffix(']').and_then(|s| s.split_once('[')) else {
        return Err(ControlError::Invalid("expected an expanded item".into()));
    };
    let now = tx.now;
    if !matches!(tx.mode, TransactionMode::Write)
        || expires <= now
        || max_parallel < 1
        || template.is_empty()
        || item.is_empty()
    {
        return Err(ControlError::Invalid("invalid item reservation".into()));
    }
    let (tx, _) = query(tx, "INSERT INTO {prefix}node_attempts \
        (run_id,node_key,attempt,claim_id,worker_session_id,event_kind,recorded_at,expires_at,outcome) \
        SELECT a.run_id,a.node_key,a.attempt,a.claim_id,a.worker_session_id,'finish',$3,a.expires_at,'expired' \
        FROM {prefix}node_attempts a WHERE a.run_id=$1 AND a.node_key=$2 AND a.event_kind='claim' \
        AND (a.expires_at<=$3 OR NOT EXISTS (SELECT 1 FROM {prefix}sandbox_worker_sessions s \
             WHERE s.session_id=a.worker_session_id AND s.expires_at>$3)) \
        AND NOT EXISTS (SELECT 1 FROM {prefix}node_attempts f WHERE f.claim_id=a.claim_id AND f.event_kind='finish')",
        vec![P::Id(run_id), P::Text(node_key.into()), P::Time(now)]).await?;
    let claim_id = Uuid::now_v7();
    let (tx, rows) = query(tx, "INSERT INTO {prefix}node_attempts \
        (run_id,node_key,attempt,claim_id,worker_session_id,event_kind,recorded_at,expires_at) \
        SELECT r.run_id,n.node_key,1+COALESCE((SELECT MAX(attempt) FROM {prefix}node_attempts WHERE run_id=$1 AND node_key=$2),0), \
        $3,$4,'claim',$5,$6 FROM {prefix}runs r JOIN {prefix}run_nodes n ON n.run_id=r.run_id \
        JOIN {prefix}sandbox_worker_sessions s ON s.session_id=$4 AND s.expires_at>$5 \
        WHERE r.run_id=$1 AND r.status='running' AND r.cancel_requested_at IS NULL \
        AND (s.principal_id IS NULL OR (s.location_id=r.location_id AND s.target=r.target)) \
        AND n.node_key=$2 AND n.status IN ('pending','running') \
        AND NOT EXISTS (SELECT 1 FROM {prefix}node_attempts a WHERE a.run_id=$1 AND a.node_key=$2 \
          AND (a.outcome='success' OR (a.event_kind='claim' AND NOT EXISTS \
          (SELECT 1 FROM {prefix}node_attempts f WHERE f.claim_id=a.claim_id AND f.event_kind='finish')))) \
        AND (SELECT COUNT(*) FROM {prefix}node_attempts a JOIN {prefix}sandbox_worker_sessions w \
          ON w.session_id=a.worker_session_id AND w.expires_at>$5 WHERE a.run_id=$1 AND a.event_kind='claim' \
          AND a.expires_at>$5 AND substr(a.node_key,1,length($7))=$7 AND NOT EXISTS \
          (SELECT 1 FROM {prefix}node_attempts f WHERE f.claim_id=a.claim_id AND f.event_kind='finish'))<$8 RETURNING attempt",
        vec![P::Id(run_id), P::Text(node_key.into()), P::Id(claim_id), P::Id(session), P::Time(now), P::Time(expires), P::Text(format!("{template}[")), P::Integer(max_parallel)]).await?;
    Ok((
        tx,
        rows.first().map(|_| ItemClaim {
            run_id,
            node_key: node_key.into(),
            claim_id,
            worker_session_id: session,
        }),
    ))
}
