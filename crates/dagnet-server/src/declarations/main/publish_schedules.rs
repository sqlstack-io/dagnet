//! Publish definition projections inside the current-snapshot transaction.

use std::collections::BTreeMap;

use serde_json::json;
use uuid::Uuid;

use crate::declarations::_helpers::trigger_state::{
    previous_state, retain_calendar_ticks, schedule_timing,
};
use crate::declarations::models::{StoredTriggerState, TriggerDefinition};
use crate::platform::models::SnapshotRecord;
use dagnet_store::store::errors::ControlError;
use dagnet_store::store::main::decode_row::decode_row;
use dagnet_store::store::main::query::query;
use dagnet_store::store::models::{ControlTransaction, Parameter};

pub async fn publish_schedules(
    mut transaction: ControlTransaction,
    snapshot: &SnapshotRecord,
    triggers: BTreeMap<String, TriggerDefinition>,
) -> Result<
    (
        ControlTransaction,
        BTreeMap<Uuid, Vec<chrono::DateTime<chrono::Utc>>>,
    ),
    ControlError,
> {
    (transaction, _) = query(transaction,
        "UPDATE {prefix}triggers SET removed_in_snapshot_id=$1 WHERE location_id=$2 AND target=$3 AND removed_in_snapshot_id IS NULL",
        vec![Parameter::Id(snapshot.snapshot_id), Parameter::Id(snapshot.location_id), Parameter::Text(snapshot.target.clone())]).await?;
    let mut problems: BTreeMap<Uuid, Vec<chrono::DateTime<chrono::Utc>>> = BTreeMap::new();
    if triggers.is_empty() {
        return Ok((transaction, problems));
    }
    let (mut transaction, mut previous) =
        previous_schedules(transaction, snapshot, &triggers).await?;
    let mut schedules: Vec<_> = Vec::new();
    let mut timings: Vec<_> = Vec::new();

    for (name, mut trigger) in triggers {
        let id = Uuid::new_v5(
            &snapshot.location_id,
            &serde_json::to_vec(&(&snapshot.target, "schedule", &name))
                .map_err(|error| ControlError::Invalid(error.to_string()))?,
        );
        let (state, dropped) = match previous.remove(&id) {
            Some(stored) => {
                let (state, dropped) = previous_state(stored, &trigger, snapshot);
                (Some(state), dropped)
            }
            None => (None, Vec::new()),
        };
        retain_calendar_ticks(&name, &mut trigger, state.as_ref(), snapshot)?;
        let definition = serde_json::to_value(&trigger)
            .map_err(|error| ControlError::Invalid(error.to_string()))?;
        schedules.push((id, name, trigger.job_key.clone(), definition));
        timings.push(schedule_timing(id, &trigger, state.as_ref(), snapshot)?);
        if !dropped.is_empty() {
            problems.insert(id, dropped);
        }
    }
    transaction = write_schedules(transaction, snapshot, json!(schedules), json!(timings)).await?;
    Ok((transaction, problems))
}

async fn write_schedules(
    mut transaction: ControlTransaction,
    snapshot: &SnapshotRecord,
    schedules: serde_json::Value,
    timings: serde_json::Value,
) -> Result<ControlTransaction, ControlError> {
    let (definitions, states) = if transaction.is_postgres() {
        (
            "(value->>0)::uuid, value->>1, value->>2, value->3 FROM jsonb_array_elements(CAST($4 AS JSONB)) AS j(value)",
            "(value->>0)::uuid, value->>1, (value->>2)::timestamptz, (value->>3)::timestamptz FROM jsonb_array_elements(CAST($1 AS JSONB)) AS j(value)",
        )
    } else {
        (
            "json_extract(value,'$[0]'), json_extract(value,'$[1]'), json_extract(value,'$[2]'), json_extract(value,'$[3]') FROM json_each($4) WHERE true",
            "json_extract(value,'$[0]'), json_extract(value,'$[1]'), json_extract(value,'$[2]'), json_extract(value,'$[3]') FROM json_each($1) WHERE true",
        )
    };
    (transaction, _) = query(transaction,
        &format!("INSERT INTO {{prefix}}triggers (location_id, target, snapshot_id, kind, trigger_id, name, job_key, definition_json) \
                  SELECT $1,$2,$3,'schedule',{definitions} ON CONFLICT (trigger_id) DO UPDATE SET job_key=excluded.job_key, \
                  definition_json=excluded.definition_json, snapshot_id=excluded.snapshot_id, removed_in_snapshot_id=NULL"),
        vec![Parameter::Id(snapshot.location_id), Parameter::Text(snapshot.target.clone()),
            Parameter::Id(snapshot.snapshot_id), Parameter::Json(schedules)]).await?;
    (transaction, _) = query(transaction,
        &format!("INSERT INTO {{prefix}}trigger_state (trigger_id, status, started_at, next_due_at) SELECT {states} \
                  ON CONFLICT (trigger_id) DO UPDATE SET status=excluded.status, next_due_at=excluded.next_due_at"),
        vec![Parameter::Json(timings)]).await?;
    Ok(transaction)
}

async fn previous_schedules(
    mut transaction: ControlTransaction,
    snapshot: &SnapshotRecord,
    triggers: &BTreeMap<String, TriggerDefinition>,
) -> Result<(ControlTransaction, BTreeMap<Uuid, StoredTriggerState>), ControlError> {
    let names = if transaction.is_postgres() {
        "SELECT jsonb_array_elements_text(CAST($3 AS JSONB))"
    } else {
        "SELECT value FROM json_each($3)"
    };
    let rows;
    (transaction, rows) = query(transaction,
        &format!("SELECT t.trigger_id, t.definition_json, s.started_at, s.last_tick_for, s.status_override \
                  FROM {{prefix}}trigger_state s JOIN {{prefix}}triggers t ON t.trigger_id=s.trigger_id \
                  WHERE t.location_id=$1 AND t.target=$2 AND t.kind='schedule' AND t.name IN ({names})"),
        vec![Parameter::Id(snapshot.location_id), Parameter::Text(snapshot.target.clone()),
            Parameter::Json(json!(triggers.keys().collect::<Vec<_>>()))]).await?;
    let mut previous: BTreeMap<Uuid, StoredTriggerState> = BTreeMap::new();
    for row in rows {
        let stored = decode_row::<StoredTriggerState>(row)?;
        previous.insert(stored.trigger_id, stored);
    }
    Ok((transaction, previous))
}
