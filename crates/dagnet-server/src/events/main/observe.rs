//! Store platform observations: each episode once, under the deterministic ID every replica gives it.

use dagnet_core::digest::main::sha256_hex::sha256_hex;
use dagnet_store::store::errors::ControlError;
use dagnet_store::store::main::query::query;
use dagnet_store::store::models::{ControlTransaction, Parameter};
use serde::Serialize;
use uuid::Uuid;

use crate::events::main::prepare_observations::prepare_observations;
use crate::events::models::PlatformEvent;
use crate::events::types::Observation;

/// Appends what `prepare_observations` keeps of `observations` to the event log, as `platform` events that name no run.
pub async fn observe<State: Serialize, Failure: Serialize, Episode: Serialize>(
    transaction: ControlTransaction,
    installation_id: Uuid,
    observations: Vec<Observation<PlatformEvent<State, Failure>, Episode>>,
) -> Result<ControlTransaction, ControlError> {
    let (mut transaction, events) =
        prepare_observations(transaction, installation_id, observations).await?;
    for event in events {
        let digest = sha256_hex(
            &serde_json::to_vec(&(event.event_type, &event.payload))
                .map_err(|error| ControlError::Invalid(error.to_string()))?,
        );
        (transaction, _) = query(
            transaction,
            "INSERT INTO {prefix}lifecycle_event_log(event_id,schema_version,producer,event_type,occurred_at,received_at,invocation_id,run_id,payload_json,content_digest) \
             VALUES($1,1,$2,$3,$4,$4,$5,NULL,$6,$7) ON CONFLICT(event_id) DO NOTHING",
            vec![
                Parameter::Text(event.event_id.to_string()),
                Parameter::Text(event.producer.into()),
                Parameter::Text(event.event_type.into()),
                Parameter::Time(event.occurred_at),
                Parameter::Text(event.invocation_id),
                Parameter::Text(event.payload.to_string()),
                Parameter::Text(digest),
            ],
        )
        .await?;
    }
    Ok(transaction)
}
