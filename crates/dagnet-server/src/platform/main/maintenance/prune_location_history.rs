use crate::platform::_helpers::retention::drain_step;
use crate::platform::constants::{LOCATION_INSTANCES, LOCATION_WORK, SENSOR_EVALUATIONS};
use crate::platform::constants::{LOCATION_RETENTION_DAYS, SENSOR_EVALUATION_RETENTION_DAYS};
use chrono::TimeDelta;
use dagnet_store::store::{
    errors::ControlError,
    models::{ControlStore, Parameter},
};
/// Remove expired work before unused sessions and keep each sensor’s newest attempt.
pub async fn prune_location_history(store: &ControlStore) -> Result<(), ControlError> {
    for step in [
        ("pruning location work", LOCATION_WORK),
        ("pruning location instances", LOCATION_INSTANCES),
    ] {
        drain_step(store, step, |now| {
            vec![Parameter::Time(
                now - TimeDelta::days(LOCATION_RETENTION_DAYS),
            )]
        })
        .await?;
    }
    drain_step(
        store,
        ("pruning sensor evaluations", SENSOR_EVALUATIONS),
        |now| {
            vec![Parameter::Time(
                now - TimeDelta::days(SENSOR_EVALUATION_RETENTION_DAYS),
            )]
        },
    )
    .await
}
