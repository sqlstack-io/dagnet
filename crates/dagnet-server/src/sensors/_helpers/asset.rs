use crate::sensors::_helpers::work::{read_evaluation_result, request_evaluation_work};
use crate::sensors::models::{AssetSensor, Direction};
use crate::sensors::models::{
    DueSensor, EventScope, NextEvent, SensorCursor, SensorEvaluationOutcome,
};
use crate::sensors::types::AssetEvaluation;
use crate::sensors::types::Sensor;
use dagnet_store::store::errors::ControlError;
use dagnet_store::store::models::{ChangeKey, ControlTransaction};
use dagnet_store::store::types::Row;
use serde_json::Value;
use uuid::Uuid;
impl Sensor for AssetSensor {
    type Event = Value;
    fn decode(row: Row) -> Result<DueSensor<Self>, ControlError> {
        dagnet_store::store::main::decode_row::decode_row(row)
    }
    fn trigger_change(id: Uuid) -> ChangeKey {
        crate::changes::models::Change::Trigger(id).into()
    }
    fn listens(&self) -> bool {
        self.when.is_some()
    }
    fn on_resume(&self) -> Option<crate::scheduler::models::SensorResume> {
        self.on_resume
    }
    fn default_status(&self) -> crate::scheduler::models::TriggerStatus {
        self.default_status
    }
    async fn backlog(
        &self,
        transaction: ControlTransaction,
        scope: EventScope<'_>,
        cursor: &SensorCursor,
    ) -> Result<(ControlTransaction, crate::sensors::models::PausedBacklog), ControlError> {
        let (tx, (events, more)) = crate::sensors::main::pending_events::pending_events(
            transaction,
            (cursor.event_storage_id, 1000),
            |tx, page| crate::sensors::_helpers::events::scan(tx, scope, self, page),
        )
        .await?;
        Ok((tx, crate::sensors::models::PausedBacklog { events, more }))
    }
    async fn skip_unordered(
        &self,
        transaction: ControlTransaction,
        _: EventScope<'_>,
    ) -> Result<ControlTransaction, ControlError> {
        Ok(transaction)
    }
    fn interval(&self) -> chrono::TimeDelta {
        chrono::TimeDelta::seconds(i64::from(self.minimum_interval_seconds.get()))
    }
    fn subject(event: &Value) -> &str {
        event["id"].as_str().unwrap_or_default()
    }
    fn abandoned_subject(event: &Value) -> Option<&str> {
        event["id"].as_str()
    }
    fn timeout_seconds(&self) -> u32 {
        self.timeout_seconds.get()
    }
    fn fingerprint(&self) -> Result<String, ControlError> {
        let behaviour = Self {
            targets: Default::default(),
            declared_at: None,
            on_resume: None,
            ..self.clone()
        };
        Ok(dagnet_core::digest::main::sha256_hex::sha256_hex(
            &serde_json::to_vec(&behaviour).map_err(|e| ControlError::Invalid(e.to_string()))?,
        ))
    }
    async fn next(
        &self,
        transaction: ControlTransaction,
        scope: EventScope<'_>,
        cursor: &SensorCursor,
    ) -> Result<(ControlTransaction, Option<NextEvent<Value>>), ControlError> {
        if self.when.is_none() {
            return Ok((transaction, None));
        }
        let (tx, events) = crate::sensors::_helpers::events::scan(
            transaction,
            scope,
            self,
            (Direction::After(cursor.event_storage_id), 1),
        )
        .await?;
        Ok((tx, Some(events.next_event(cursor))))
    }
    async fn dispatch(
        transaction: ControlTransaction,
        request: &AssetEvaluation,
        _: bool,
    ) -> Result<ControlTransaction, ControlError> {
        request_evaluation_work(transaction, request).await
    }
    async fn result(
        transaction: ControlTransaction,
        request: &AssetEvaluation,
    ) -> Result<(ControlTransaction, Option<SensorEvaluationOutcome>), ControlError> {
        read_evaluation_result(transaction, request).await
    }
    async fn delivered(
        transaction: ControlTransaction,
        _: &AssetEvaluation,
    ) -> Result<ControlTransaction, ControlError> {
        Ok(transaction)
    }
}
