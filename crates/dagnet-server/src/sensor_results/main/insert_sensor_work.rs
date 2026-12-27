//! Pin a sensor call to the evaluation's snapshot and generation, with the host's request encoding.
use crate::sensors::constants::SENSOR_WORK_GRACE_SECONDS;
use crate::sensors::types::{Evaluation, Sensor};
use chrono::TimeDelta;
use dagnet_store::store::errors::ControlError;
use dagnet_store::store::main::query::query;
use dagnet_store::store::models::{ControlTransaction, Parameter};

pub async fn insert_sensor_work<D: Sensor>(
    transaction: ControlTransaction,
    evaluation: &Evaluation<D>,
    request: serde_json::Value,
) -> Result<ControlTransaction, ControlError> {
    let expires_at = evaluation.requested_at
        + TimeDelta::seconds(
            i64::from(evaluation.definition.timeout_seconds()) + SENSOR_WORK_GRACE_SECONDS,
        );
    let (transaction, _) = query(transaction,
        "INSERT INTO {prefix}location_work \
         (request_id,location_id,target,snapshot_id,generation,request_json,requested_by,requested_at,expires_at) \
         SELECT $1,$2,$3,snapshot_id,generation,$4,'system:sensor',$5,$6 FROM {prefix}snapshots WHERE snapshot_id=$7",
        vec![Parameter::Id(evaluation.evaluation_id), Parameter::Id(evaluation.location_id), Parameter::Text(evaluation.target.clone()),
            Parameter::Json(request), Parameter::Time(evaluation.requested_at),
            Parameter::Time(expires_at), Parameter::Id(evaluation.snapshot_id)]).await?;
    Ok(transaction)
}
