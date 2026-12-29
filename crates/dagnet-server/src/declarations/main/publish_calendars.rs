//! Publish definition projections inside the current-snapshot transaction.

use std::collections::BTreeMap;

use serde_json::json;
use uuid::Uuid;

use crate::declarations::_helpers::trigger_state::schedule_timing;
use crate::declarations::models::{StoredTriggerState, TriggerDefinition};
use crate::platform::models::SnapshotRecord;
use dagnet_store::store::errors::ControlError;
use dagnet_store::store::main::decode_row::decode_row;
use dagnet_store::store::main::query::query;
use dagnet_store::store::models::{ControlTransaction, Parameter};

/// Hosts supply source-bound renewal metadata separately so finite schedules keep their wire shape.
pub async fn publish_calendars(
    transaction: ControlTransaction,
    snapshot: &SnapshotRecord,
    (triggers, mut renewals): (
        BTreeMap<String, TriggerDefinition>,
        BTreeMap<String, crate::calendars::models::CalendarRenewal>,
    ),
) -> Result<
    (
        ControlTransaction,
        BTreeMap<Uuid, Vec<chrono::DateTime<chrono::Utc>>>,
    ),
    ControlError,
> {
    use crate::declarations::_helpers::checkpoint::{
        activate, deactivate, prior, schedule_id, supersede,
    };
    let transaction = deactivate(transaction, snapshot).await?;
    let (mut transaction, mut previous) =
        previous_schedules(transaction, snapshot, &triggers).await?;
    let mut problems: BTreeMap<Uuid, Vec<chrono::DateTime<chrono::Utc>>> = BTreeMap::new();
    let mut schedules: Vec<_> = Vec::new();
    let mut timings: Vec<_> = Vec::new();

    for (name, mut trigger) in triggers {
        let id = schedule_id(snapshot, &name)?;
        let (same, state, dropped) = prior(previous.remove(&id), &trigger, snapshot);
        (transaction, trigger) = activate(
            transaction,
            (snapshot, (id, same), &name),
            (trigger, renewals.remove(&name), state.as_ref()),
        )
        .await?;
        timings.push(schedule_timing(id, &trigger, state.as_ref(), snapshot)?);
        schedules.push((id, name, trigger.job_key.clone(), trigger));
        if !dropped.is_empty() {
            problems.insert(id, dropped);
        }
    }
    if !renewals.is_empty() {
        return Err(ControlError::Invalid(
            "Calendar renewal requires a declared schedule".into(),
        ));
    }
    if !schedules.is_empty() {
        transaction =
            write_schedules(transaction, snapshot, json!(schedules), json!(timings)).await?;
    }
    transaction = supersede(transaction, snapshot).await?;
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
        &format!("SELECT t.trigger_id, t.snapshot_id, t.removed_in_snapshot_id, t.definition_json, s.started_at, s.last_tick_for, s.status_override, \
                  (SELECT r.checkpoint_json FROM {{prefix}}calendar_results r WHERE r.trigger_id=t.trigger_id AND r.snapshot_id=t.snapshot_id \
                   AND r.acceptance IS NOT NULL ORDER BY r.acceptance DESC LIMIT 1) AS checkpoint_json \
                  FROM {{prefix}}trigger_state s JOIN {{prefix}}triggers t ON t.trigger_id=s.trigger_id \
                  WHERE t.location_id=$1 AND t.target=$2 AND t.kind='schedule' AND t.name IN ({names})"),
        vec![Parameter::Id(snapshot.location_id), Parameter::Text(snapshot.target.clone()),
            Parameter::Json(json!(triggers.keys().collect::<Vec<_>>()))]).await?;
    let mut previous: BTreeMap<Uuid, StoredTriggerState> = BTreeMap::new();
    for row in rows {
        let mut stored = decode_row::<StoredTriggerState>(row)?;
        if stored.removed_in_snapshot_id.is_some() {
            stored.definition_json = serde_json::Value::Null;
        } else if let Some(mut checkpoint) = stored.checkpoint_json.take() {
            checkpoint.discard_consumed(stored.last_tick_for);
            stored.definition_json = json!(checkpoint.definition);
        }
        previous.insert(stored.trigger_id, stored);
    }
    (transaction, _) = query(transaction,
        "UPDATE {prefix}triggers SET removed_in_snapshot_id=$1 WHERE location_id=$2 AND target=$3 AND removed_in_snapshot_id IS NULL",
        vec![Parameter::Id(snapshot.snapshot_id), Parameter::Id(snapshot.location_id), Parameter::Text(snapshot.target.clone())]).await?;
    Ok((transaction, previous))
}
