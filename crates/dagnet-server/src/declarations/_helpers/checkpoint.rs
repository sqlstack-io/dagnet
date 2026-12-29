use crate::calendars::main::accept::accept;
use crate::calendars::models::{Accepted, CalendarRenewal, Checkpoint};
use crate::declarations::{
    _helpers::trigger_state::retain_calendar_ticks,
    models::{PreviousTriggerState, TriggerDefinition},
};
use crate::platform::models::SnapshotRecord;
use dagnet_control::scheduler::{constants::MAX_TICKS_PER_BATCH, models::Schedule};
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
    let Some(mut renewal) = renewal else {
        retain_calendar_ticks(name, &mut definition, state, snapshot)?;
        return Ok((tx, definition));
    };
    let (tx, rows) = query(tx, "SELECT checkpoint_json FROM {prefix}calendar_results WHERE trigger_id=$1 AND snapshot_id=$2 AND acceptance IS NOT NULL ORDER BY acceptance DESC LIMIT 1", vec![P::Id(id),P::Id(snapshot.snapshot_id)]).await?;
    let Schedule::Calendar { times, refresh_at } = &definition.schedule else {
        return Err(ControlError::Invalid("Only calendars can renew".into()));
    };
    if renewal.callback.trim().is_empty()
        || renewal.horizon_seconds == 0
        || *refresh_at >= renewal.evaluated_through
        || times.len() > MAX_TICKS_PER_BATCH
        || times
            .last()
            .is_some_and(|t| *t >= renewal.evaluated_through)
    {
        return Err(ControlError::Invalid(
            "Expected a callback and calendar times and refresh before the coverage end".into(),
        ));
    }
    if let Some(row) = rows.into_iter().next() {
        let previous = decode_row::<Accepted>(row)?.checkpoint_json;
        if previous.manifest_digest != snapshot.manifest_digest {
            return Err(ControlError::Invalid(
                "Calendar source changed within a snapshot".into(),
            ));
        }
        definition.schedule = previous.definition.schedule;
        if same {
            return Ok((tx, definition));
        }
        renewal = previous.renewal;
        if let Schedule::Calendar { times, .. } = &mut definition.schedule {
            times.retain(|time| *time >= now);
        }
    }
    let mut boundary = snapshot.clone();
    boundary.published_at = now;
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

pub(crate) async fn supersede(
    tx: ControlTransaction,
    snapshot: &SnapshotRecord,
) -> Result<ControlTransaction, ControlError> {
    let now = tx.now;
    let (tx,_) = query(tx,"INSERT INTO {prefix}calendar_results(request_id,trigger_id,snapshot_id,activation,completed_at,outcome) \
        SELECT q.request_id,q.trigger_id,q.snapshot_id,q.activation,$3,'superseded' FROM {prefix}calendar_requests q \
        WHERE q.location_id=$1 AND q.target=$2 AND NOT EXISTS (SELECT 1 FROM {prefix}calendar_results r WHERE r.request_id=q.request_id) \
        AND NOT EXISTS (SELECT 1 FROM {prefix}triggers t WHERE t.trigger_id=q.trigger_id AND t.removed_in_snapshot_id IS NULL AND t.snapshot_id=q.snapshot_id)",
        vec![P::Id(snapshot.location_id),P::Text(snapshot.target.clone()),P::Time(now)]).await?;
    Ok(tx)
}
