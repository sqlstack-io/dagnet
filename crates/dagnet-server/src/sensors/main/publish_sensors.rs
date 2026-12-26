//! Sensor publication keeps operator overrides and immutable cursor history across deployments; a sensor starts no one job. A new sensor, or a polling sensor that now waits for events, starts from now, and a deployment that turns a paused sensor on applies its `on_resume`, else starts it from now.

use std::collections::BTreeMap;

use serde_json::{Value, json};
use uuid::Uuid;

use crate::platform::models::SnapshotRecord;
use crate::sensors::_helpers::publication::{abandon_skipped, previous_sensors, write_sensors};
use crate::sensors::main::deployment_skip::deployment_skip;
use crate::sensors::types::Sensor;
use dagnet_store::store::errors::ControlError;
use dagnet_store::store::models::{ControlTransaction, Parameter};

/// Publishes `sensors` at `snapshot`'s boundary, and returns the name and trigger ID of each listening sensor whose cursor this deployment started, so a host can deliver what its source already holds.
pub async fn publish_sensors<'a, D: Sensor>(
    transaction: ControlTransaction,
    snapshot: &SnapshotRecord,
    sensors: &'a BTreeMap<String, D>,
) -> Result<(ControlTransaction, Vec<(&'a str, Uuid)>), ControlError> {
    if sensors.is_empty() {
        return Ok((transaction, Vec::new()));
    }
    let (mut transaction, previous, newest) = previous_sensors(transaction, snapshot).await?;
    let mut records: Vec<Value> = Vec::new();
    let mut states: Vec<Value> = Vec::new();
    let mut started: Vec<(&str, Uuid)> = Vec::new();
    let mut skipped: Vec<Value> = Vec::new();
    for (name, sensor) in sensors {
        let trigger_id = Uuid::new_v5(
            &snapshot.location_id,
            &serde_json::to_vec(&(&snapshot.target, "sensor", name))
                .map_err(|e| ControlError::Invalid(e.to_string()))?,
        );
        let old = previous.get(trigger_id.to_string().as_str());
        records.push(json!({"trigger_id":trigger_id,"name":name,"definition_json":transaction.json_cell(Parameter::Json(json!(sensor)))}));
        let status = sensor.default_status();
        let mut cursor = Value::Null;
        if let Some(after) =
            deployment_skip((sensor.listens(), status, sensor.on_resume()), old, newest)?
        {
            if old.is_some() {
                skipped.push(json!({"trigger_id":trigger_id}));
            }
            if sensor.listens() {
                cursor = transaction.json_cell(Parameter::Json(after));
                started.push((name, trigger_id));
            }
        }
        states.push(json!({"trigger_id":trigger_id,"status":status.as_str(),"cursor_json":cursor}));
    }
    transaction = abandon_skipped::<D>(transaction, skipped).await?;
    transaction = write_sensors(transaction, snapshot, (records, states)).await?;
    Ok((transaction, started))
}
