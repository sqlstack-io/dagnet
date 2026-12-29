use crate::calendars::models::{Live, Pending};
use crate::changes::models::Change;
use crate::declarations::main::trigger_timing::trigger_timing;
use dagnet_store::store::{
    errors::ControlError,
    main::{query::query, query_records::query_records},
    models::{ControlTransaction, Parameter as P},
};
use serde_json::json;
use uuid::Uuid;

pub(crate) async fn current(
    tx: ControlTransaction,
    id: Uuid,
) -> Result<(ControlTransaction, Option<Live>), ControlError> {
    let (tx, mut rows) = query_records(
        tx,
        "SELECT t.trigger_id, t.snapshot_id, t.location_id, t.target, v.environment_hash, r.activation, r.checkpoint_json, s.started_at, s.last_tick_for, s.status_override \
             FROM {prefix}triggers t \
             JOIN {prefix}trigger_state s ON s.trigger_id=t.trigger_id \
             JOIN {prefix}current_snapshots c ON c.location_id=t.location_id AND c.target=t.target AND c.snapshot_id=t.snapshot_id \
             JOIN {prefix}snapshots v ON v.snapshot_id=c.snapshot_id \
             JOIN {prefix}locations l ON l.location_id=t.location_id AND l.archived_at IS NULL \
             JOIN {prefix}calendar_results r ON r.trigger_id=t.trigger_id AND r.snapshot_id=t.snapshot_id \
             WHERE t.trigger_id=$1 AND t.removed_in_snapshot_id IS NULL AND r.acceptance IS NOT NULL \
             ORDER BY r.acceptance DESC LIMIT 1",
        vec![
            P::Id(id),
        ],
    )
    .await?;
    let mut active: Option<Live> = rows.pop();
    if let Some(live) = &mut active {
        live.checkpoint_json.discard_consumed(live.last_tick_for);
    }
    Ok((tx, active))
}

pub(crate) async fn restore(
    tx: ControlTransaction,
    live: &Live,
) -> Result<ControlTransaction, ControlError> {
    let definition = &live.checkpoint_json.definition;
    let (status, next) = trigger_timing(
        definition,
        live.started_at,
        live.last_tick_for,
        live.status_override,
    )?;
    let (tx, _) = query(
        tx,
        "UPDATE {prefix}triggers SET definition_json=$2 \
             WHERE trigger_id=$1 AND definition_json<>$2",
        vec![P::Id(live.trigger_id), P::Json(json!(definition))],
    )
    .await?;
    let (mut tx, _) = query(
        tx,
        "UPDATE {prefix}trigger_state SET status=$2, next_due_at=$3 \
             WHERE trigger_id=$1 AND (status<>$2 OR next_due_at IS DISTINCT \
             FROM $3)",
        vec![
            P::Id(live.trigger_id),
            P::Text(status.as_str().into()),
            P::OptionalTime(next),
        ],
    )
    .await?;
    tx.changes.insert(Change::Trigger(live.trigger_id));
    Ok(tx)
}

pub(crate) async fn fail(
    tx: ControlTransaction,
    pending: &Pending,
    reason: &str,
) -> Result<ControlTransaction, ControlError> {
    let q = &pending.request_json;
    let retry = tx.now + chrono::Duration::seconds(5_i64 << pending.attempt.clamp(1, 7));
    let now = tx.now;
    let outcome = if now >= q.expires_at {
        "expired"
    } else {
        "failed"
    };
    let (mut tx, _) = query(
        tx,
        "INSERT INTO {prefix}calendar_results(request_id, trigger_id, snapshot_id, activation, completed_at, outcome, retry_at, failure) \
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8)",
        vec![
            P::Id(q.request_id),
            P::Id(q.trigger_id),
            P::Id(q.snapshot_id),
            P::Id(q.activation),
            P::Time(now),
            P::Text(outcome.into()),
            P::Time(retry),
            P::Text(reason.into()),
        ],
    )
    .await?;
    tx.changes.insert(Change::Trigger(q.trigger_id));
    Ok(tx)
}
