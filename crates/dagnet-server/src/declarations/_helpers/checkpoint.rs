use crate::calendars::main::accept::accept;
use crate::calendars::models::{Accepted, CalendarRenewal, Checkpoint};
use crate::declarations::{
    _helpers::trigger_state::retain_calendar_ticks,
    models::{PreviousTriggerState, TriggerDefinition},
};
use crate::platform::models::SnapshotRecord;
use dagnet_control::scheduler::models::Schedule;
use dagnet_store::store::{
    errors::ControlError,
    main::{decode_row::decode_row, query::query},
    models::{ControlTransaction, Parameter as P},
};
use uuid::Uuid;

pub(crate) fn prior(
    stored: Option<crate::declarations::models::StoredTriggerState>,
    trigger: &TriggerDefinition,
    snapshot: &SnapshotRecord,
) -> (
    bool,
    Option<PreviousTriggerState>,
    Vec<chrono::DateTime<chrono::Utc>>,
) {
    let Some(stored) = stored else {
        return (false, None, Vec::new());
    };
    let same =
        stored.snapshot_id == snapshot.snapshot_id && stored.removed_in_snapshot_id.is_none();
    let (state, dropped) =
        crate::declarations::_helpers::trigger_state::previous_state(stored, trigger, snapshot);
    (same, Some(state), dropped)
}

pub(crate) fn schedule_id(snapshot: &SnapshotRecord, name: &str) -> Result<Uuid, ControlError> {
    Ok(Uuid::new_v5(
        &snapshot.location_id,
        &serde_json::to_vec(&(&snapshot.target, "schedule", name))
            .map_err(|error| ControlError::Invalid(error.to_string()))?,
    ))
}

pub(crate) async fn activate(
    tx: ControlTransaction,
    (snapshot, (id, same), name): (&SnapshotRecord, (Uuid, bool), &str),
    (mut definition, renewal, state): (
        TriggerDefinition,
        Option<CalendarRenewal>,
        Option<&PreviousTriggerState>,
    ),
) -> Result<(ControlTransaction, TriggerDefinition), ControlError> {
    let now = tx.now;
    let mut boundary = snapshot.clone();
    boundary.published_at = now;
    let Some(mut renewal) = renewal else {
        if snapshot.published_at < now
            && state.is_some()
            && let Schedule::Calendar { times, .. } = &mut definition.schedule
        {
            times.retain(|date| *date >= now);
        }
        retain_calendar_ticks(name, &mut definition, state, &boundary)?;
        return Ok((tx, definition));
    };
    renewal.validate(&definition)?;
    let (tx, rows) = query(
        tx,
        "SELECT checkpoint_json FROM {prefix}calendar_results \
         WHERE trigger_id=$1 AND snapshot_id=$2 AND acceptance IS NOT NULL \
         ORDER BY acceptance DESC LIMIT 1",
        vec![P::Id(id), P::Id(snapshot.snapshot_id)],
    )
    .await?;
    if let Some(row) = rows.into_iter().next() {
        let mut previous = decode_row::<Accepted>(row)?.checkpoint_json;
        if previous.manifest_digest != snapshot.manifest_digest {
            return Err(ControlError::Invalid(
                "Calendar source changed within a snapshot".into(),
            ));
        }
        previous.discard_consumed(state.and_then(|s| s.last_tick_for));
        definition.schedule = previous.definition.schedule;
        if same {
            return Ok((tx, definition));
        }
        renewal = previous.renewal;
        if let Schedule::Calendar { times, .. } = &mut definition.schedule {
            times.retain(|time| *time >= now);
        }
    }
    retain_calendar_ticks(name, &mut definition, state, &boundary)?;
    let activation = Uuid::now_v7();
    let checkpoint = Checkpoint {
        renewal,
        definition,
        manifest_digest: snapshot.manifest_digest.clone(),
        activated_at: now,
    };
    let tx = accept(
        tx,
        (id, snapshot.snapshot_id, activation),
        (activation, &checkpoint),
    )
    .await?;
    Ok((tx, checkpoint.definition))
}

/// Close only the intervals removed in this transaction, before replacing their definitions.
pub(crate) async fn deactivate(
    tx: ControlTransaction,
    snapshot: &SnapshotRecord,
) -> Result<(ControlTransaction, bool), ControlError> {
    let (tx, removed) = query(tx,
        "UPDATE {prefix}triggers SET removed_in_snapshot_id=$1 WHERE location_id=$2 AND target=$3 AND removed_in_snapshot_id IS NULL \
         RETURNING CASE WHEN kind='schedule' AND snapshot_id<>$1 THEN trigger_id END AS outgoing",
        vec![P::Id(snapshot.snapshot_id), P::Id(snapshot.location_id), P::Text(snapshot.target.clone())]).await?;
    let outgoing: Vec<_> = removed
        .iter()
        .filter_map(|row| row["outgoing"].as_str())
        .collect();
    if outgoing.is_empty() {
        return Ok((tx, false));
    }
    let now = tx.now;
    let ids = if tx.is_postgres() {
        "SELECT jsonb_array_elements_text(CAST($1 AS JSONB))::uuid"
    } else {
        "SELECT value FROM json_each($1)"
    };
    let (mut tx, rows) = query(tx,
        &format!("SELECT r.activation FROM {{prefix}}triggers t JOIN {{prefix}}calendar_results r ON r.request_id=( \
         SELECT a.request_id FROM {{prefix}}calendar_results a WHERE a.trigger_id=t.trigger_id \
         AND a.snapshot_id=t.snapshot_id AND a.acceptance IS NOT NULL ORDER BY a.acceptance DESC LIMIT 1) \
         WHERE t.trigger_id IN ({ids})"), vec![P::Json(serde_json::json!(outgoing))]).await?;
    for row in rows {
        let activation: Uuid = serde_json::from_value(row["activation"].clone())
            .map_err(|error| ControlError::Invalid(error.to_string()))?;
        (tx, _) = query(tx,
            "INSERT INTO {prefix}calendar_results(request_id,trigger_id,snapshot_id,activation,completed_at,outcome) \
             SELECT $1,trigger_id,snapshot_id,activation,$2,'deactivated' FROM {prefix}calendar_results WHERE request_id=$3",
            vec![P::Id(Uuid::new_v5(&activation,b"deactivated")), P::Time(now), P::Id(activation)]).await?;
    }
    Ok((tx, true))
}

pub(crate) async fn supersede(
    tx: ControlTransaction,
    snapshot: &SnapshotRecord,
) -> Result<ControlTransaction, ControlError> {
    let now = tx.now;
    let (tx, _) = query(
        tx,
        "INSERT INTO {prefix}calendar_results(request_id, trigger_id, snapshot_id, activation, completed_at, outcome) \
             SELECT q.request_id, q.trigger_id, q.snapshot_id, q.activation, $3, 'superseded' \
             FROM {prefix}calendar_requests q \
             WHERE q.location_id=$1 AND q.target=$2 \
             AND NOT EXISTS (SELECT 1 \
             FROM {prefix}calendar_results r \
             WHERE r.request_id=q.request_id) \
             AND NOT EXISTS (SELECT 1 \
             FROM {prefix}triggers t \
             WHERE t.trigger_id=q.trigger_id AND t.removed_in_snapshot_id IS NULL AND t.snapshot_id=q.snapshot_id)",
        vec![
            P::Id(snapshot.location_id),
            P::Text(snapshot.target.clone()),
            P::Time(now),
        ],
    )
    .await?;
    Ok(tx)
}
