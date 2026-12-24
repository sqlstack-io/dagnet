//! Inspect events without touching the scheduler's cursor or deliveries.
use crate::scheduler::models::SensorEventChoice;
use crate::sensors::{
    _helpers::events::scan,
    main::recent_events::recent_events,
    models::{AssetSensor, Direction, EventScope},
};
use dagnet_store::store::{
    errors::ControlError,
    main::query::query,
    models::{ControlTransaction, Parameter},
};
use serde_json::Value;
use uuid::Uuid;

/// The published sensor's definition and the events `choice` picks, read in the caller's transaction.
pub async fn read_trial(
    tx: ControlTransaction,
    (location_id, target): (Uuid, &str),
    (name, choice): (&str, &SensorEventChoice),
) -> Result<(ControlTransaction, (Value, Vec<Value>)), ControlError> {
    let (tx,rows)=query(tx,"SELECT trigger_id,snapshot_id,definition_json FROM {prefix}triggers WHERE location_id=$1 AND target=$2 AND name=$3 AND kind='sensor' AND removed_in_snapshot_id IS NULL",vec![Parameter::Id(location_id),Parameter::Text(target.into()),Parameter::Text(name.into())]).await?;
    let row = rows.first().ok_or_else(|| {
        ControlError::Invalid(format!("sensor {name} isn't published on target {target}"))
    })?;
    let invalid = |e: serde_json::Error| ControlError::Invalid(e.to_string());
    let definition: AssetSensor =
        serde_json::from_value(row["definition_json"].clone()).map_err(invalid)?;
    let scope = EventScope {
        location_id,
        target,
        trigger_id: serde_json::from_value(row["trigger_id"].clone()).map_err(invalid)?,
        snapshot_id: serde_json::from_value(row["snapshot_id"].clone()).map_err(invalid)?,
        origin: None,
    };
    let (tx, events) = match choice {
        SensorEventChoice::Recent { .. } | SensorEventChoice::Latest => {
            let limit = match choice {
                SensorEventChoice::Recent { limit } => (*limit as usize).clamp(1, 100),
                _ => 1,
            };
            recent_events(tx, limit, |tx, page| scan(tx, scope, &definition, page)).await?
        }
        _ if definition.when.is_none() => {
            return Err(ControlError::Invalid(
                "Polling sensors use --latest, not --run or --event".into(),
            ));
        }
        SensorEventChoice::Event { event_id } => {
            let id = event_id
                .strip_prefix("run:")
                .ok_or_else(|| ControlError::Invalid("Expected a run event ID".into()))?
                .parse()
                .map_err(|e: uuid::Error| ControlError::Invalid(e.to_string()))?;
            run_event(tx, scope, &definition, id).await?
        }
        SensorEventChoice::Run { run_id } => run_event(tx, scope, &definition, *run_id).await?,
    };
    Ok((tx, (row["definition_json"].clone(), events)))
}
async fn run_event(
    tx: ControlTransaction,
    scope: EventScope<'_>,
    definition: &AssetSensor,
    id: Uuid,
) -> Result<(ControlTransaction, Vec<Value>), ControlError> {
    let (tx,rows)=query(tx,"SELECT last_event_storage_id FROM {prefix}runs WHERE location_id=$1 AND target=$2 AND run_id=$3 AND ended_at IS NOT NULL",vec![Parameter::Id(scope.location_id),Parameter::Text(scope.target.into()),Parameter::Id(id)]).await?;
    let position = rows
        .first()
        .and_then(|r| r["last_event_storage_id"].as_i64())
        .ok_or_else(|| {
            ControlError::Invalid("No terminal run in this location and target".into())
        })?;
    let (tx, page) = scan(tx, scope, definition, (Direction::After(position - 1), 1)).await?;
    Ok((
        tx,
        page.events
            .into_iter()
            .filter(|event| event["run_id"] == id.to_string())
            .collect(),
    ))
}
