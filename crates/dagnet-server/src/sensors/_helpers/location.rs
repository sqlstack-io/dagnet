//! Sensor calls expire at their deadline. Only plans and republishes use progress stalls.
use crate::changes::models::{Change, ChangeTopic};
use crate::platform::{
    models::StoredLocationWork,
    types::{HeartbeatReport, WorkCompletion, WorkRecord},
};
use crate::sensors::{
    constants::SENSOR_WORK_GRACE_SECONDS,
    models::{SensorAnswer, SensorFunctionOutcome, SensorHeartbeat, SensorWork},
};
use dagnet_store::store::{
    errors::ControlError,
    models::{ChangeKey, ControlTransaction},
};
use uuid::Uuid;

impl HeartbeatReport for SensorHeartbeat {
    fn target(&self) -> &str {
        &self.target
    }
    fn session_id(&self) -> Uuid {
        self.session_id
    }
    fn event_id(&self) -> Uuid {
        self.event_id
    }
    fn topic() -> impl serde::Serialize + Send {
        ChangeTopic::LocationHealth
    }
    fn change(&self, id: Uuid) -> ChangeKey {
        Change::LocationHealth(id, self.target.clone()).into()
    }
    async fn fence_overdue(
        &self,
        tx: ControlTransaction,
        _: Uuid,
    ) -> Result<ControlTransaction, ControlError> {
        Ok(tx)
    }
}

impl WorkRecord for SensorWork {
    /// The shared candidate query admits sensors only through its current-epoch check.
    const KINDS: &'static [&'static str] = &[];
    fn expires_at(&self) -> chrono::DateTime<chrono::Utc> {
        self.expires_at
    }
    fn lease_seconds(&self) -> i64 {
        i64::from(
            self.request_json
                .evaluation
                .definition
                .timeout_seconds
                .get(),
        ) + SENSOR_WORK_GRACE_SECONDS
    }
    fn location_id(&self) -> Uuid {
        self.request_json.evaluation.location_id
    }
    fn progress_target(&self) -> Result<&str, ControlError> {
        Ok(self.target())
    }
    fn completed_claim(&self) -> Option<Uuid> {
        self.result_json.as_ref().map(|result| result.claim_id)
    }
    async fn close_stalled(
        _: ControlTransaction,
        _: &StoredLocationWork<Self>,
    ) -> Result<ControlTransaction, ControlError> {
        Err(ControlError::Fenced(None))
    }
    async fn fail_stalled(
        tx: ControlTransaction,
        _: (Uuid, &str),
    ) -> Result<ControlTransaction, ControlError> {
        Ok(tx)
    }
}

impl WorkCompletion for SensorWork {
    type Outcome = SensorAnswer;
    type Attachments = ();
    fn target(&self) -> &str {
        &self.request_json.evaluation.target
    }
    fn previous(&self) -> Option<&SensorAnswer> {
        self.result_json.as_ref()
    }
    fn claim(result: &SensorAnswer) -> (Uuid, Uuid) {
        (result.claim_id, result.session_id)
    }
    async fn accepts(
        &self,
        tx: ControlTransaction,
        result: &SensorAnswer,
    ) -> Result<(ControlTransaction, bool), ControlError> {
        let valid = match &result.outcome {
            SensorFunctionOutcome::Requested { runs, .. } => {
                runs.len() <= crate::sensors::constants::MAX_SENSOR_RUN_REQUESTS
                    && runs.iter().all(|r| {
                        !r.job.trim().is_empty()
                            && !r.run_key.trim().is_empty()
                            && !r.run_key.contains('\0')
                    })
            }
            SensorFunctionOutcome::Skipped { reason, .. } => !reason.trim().is_empty(),
            _ => true,
        };
        Ok((tx, valid))
    }
    async fn store_attachments(
        tx: ControlTransaction,
        _: Uuid,
        _: &(),
    ) -> Result<ControlTransaction, ControlError> {
        Ok(tx)
    }
}
