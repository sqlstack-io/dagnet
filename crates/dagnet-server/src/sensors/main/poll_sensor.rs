//! Scope a callback and its verified source to the location's registered session.
use crate::platform::{
    main::{
        maintenance::location_heartbeat::location_heartbeat,
        work::claim_location_work::claim_location_work,
    },
    models::{LocationWorkPoll, LocationWorkScope},
};
use crate::sensors::models::{SensorHeartbeat, SensorWork};
use dagnet_store::store::{
    errors::ControlError,
    main::read_records::read_records,
    models::{ControlStore, Parameter},
};
use serde_json::{Value, json};
use uuid::Uuid;

pub async fn poll_sensor(
    store: &ControlStore,
    (location, target): (Uuid, &str),
    session_id: Uuid,
) -> Result<Option<Value>, ControlError> {
    let report = SensorHeartbeat {
        target: target.into(),
        session_id,
        event_id: Uuid::now_v7(),
    };
    location_heartbeat(store, location, &report, || None).await?;
    let poll = LocationWorkPoll {
        session_id,
        target: target.into(),
        scope: LocationWorkScope::Work,
        held: Vec::new(),
    };
    let Some((record, claim_id, _)) =
        claim_location_work::<SensorWork>(store, location, &poll).await?
    else {
        return Ok(None);
    };
    let evaluation = record.request_json.evaluation;
    let rows:Vec<Value>=read_records(store,"SELECT source FROM {prefix}publications WHERE location_id=$1 AND target=$2 AND snapshot_id=$3 AND generation IS NOT NULL AND name='default'",vec![Parameter::Id(location),Parameter::Text(target.into()),Parameter::Id(evaluation.snapshot_id)]).await?;
    let row = rows.first().ok_or(ControlError::Fenced(None))?;
    Ok(Some(
        json!({"evaluation":evaluation,"claim_id":claim_id,"source":row["source"]}),
    ))
}
