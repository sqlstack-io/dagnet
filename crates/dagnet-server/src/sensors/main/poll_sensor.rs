//! Scope a callback and its verified source to the location's registered session.
use crate::platform::{
    main::{
        maintenance::location_heartbeat::location_heartbeat,
        work::claim_location_work::claim_location_work,
    },
    models::{LocationWorkPoll, LocationWorkScope},
};
use crate::sensors::models::{SensorHeartbeat, SensorWork};
use dagnet_store::snapshots::main::default_source::default_source;
use dagnet_store::store::{errors::ControlError, models::ControlStore};
use serde_json::{Value, json};
use uuid::Uuid;

pub async fn poll_sensor(
    store: &ControlStore,
    (location, target): (Uuid, &str),
    session_id: Uuid,
) -> Result<Option<Value>, ControlError> {
    let report = SensorHeartbeat {
        calendar_renewal: false,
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
    let source = default_source(store, (location, target, evaluation.snapshot_id))
        .await?
        .ok_or(ControlError::Fenced(None))?;
    Ok(Some(
        json!({"evaluation":evaluation,"claim_id":claim_id,"source":source}),
    ))
}
