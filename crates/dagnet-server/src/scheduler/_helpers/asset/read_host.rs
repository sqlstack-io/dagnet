//! What asset projects show of their published jobs, triggers and snapshots.
use crate::declarations::models::PublishedDeclarations;
use crate::declarations::types::PublishedReadHost;
use crate::scheduler::models::AssetRunHost;
use crate::sensors::models::AssetSensor;
use dagnet_control::scheduler::models::Schedule;
use dagnet_store::store::errors::ControlError;
use dagnet_store::store::models::{ControlTransaction, Parameter};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
use uuid::Uuid;

impl PublishedReadHost for AssetRunHost {
    type Trigger = Value;
    fn schedule(trigger: &Value) -> Result<Option<Schedule>, ControlError> {
        trigger
            .get("schedule")
            .map(|schedule| serde_json::from_value(schedule.clone()))
            .transpose()
            .map_err(|error| ControlError::Invalid(format!("stored schedule: {error}")))
    }
    type Sensor = AssetSensor;
    /// Asset sensors are Python functions, which view already shows.
    async fn may_read_sources(
        transaction: ControlTransaction,
        _: Uuid,
        _: (Uuid, &str, BTreeSet<String>),
    ) -> Result<(ControlTransaction, bool), ControlError> {
        Ok((transaction, true))
    }
    /// Asset publications carry no declaration sources yet.
    async fn declarations(
        transaction: ControlTransaction,
        _: Uuid,
    ) -> Result<(ControlTransaction, PublishedDeclarations), ControlError> {
        Ok((transaction, PublishedDeclarations::default()))
    }
    type Work = Value;
    type ShownWork = Value;
    fn shown_work(work: &Value) -> Value {
        work.clone()
    }
    /// Asset locations publish no connection settings.
    type Connection = Value;
    async fn connections(
        transaction: ControlTransaction,
        _: Vec<Parameter>,
    ) -> Result<(ControlTransaction, BTreeMap<Uuid, Value>), ControlError> {
        Ok((transaction, BTreeMap::new()))
    }
}
