//! A sensor's function runs on its location; only this location-scoped work crosses to it, and only data comes back. Its calls expire at their deadline; only plans and republishes use progress stalls.

use chrono::TimeDelta;
use serde_json::json;

use crate::changes::models::{Change, ChangeTopic};
use crate::platform::main::work::read_location_work::read_location_work;
use crate::platform::models::StoredLocationWork;
use crate::platform::types::{HeartbeatReport, WorkCompletion, WorkRecord};
use crate::sensor_results::main::apply_sensor_result::apply_sensor_result;
use crate::sensors::constants::SENSOR_WORK_GRACE_SECONDS;
use crate::sensors::models::{AbandonReason, SensorEvaluationOutcome, SensorFunctionOutcome};
use crate::sensors::models::{SensorAnswer, SensorHeartbeat, SensorWork};
use crate::sensors::types::AssetEvaluation;
use dagnet_store::store::errors::ControlError;
use dagnet_store::store::main::query::query;
use dagnet_store::store::models::ChangeKey;
use dagnet_store::store::models::{ControlTransaction, Parameter};
use uuid::Uuid;

pub(crate) async fn request_evaluation_work(
    transaction: ControlTransaction,
    evaluation: &AssetEvaluation,
) -> Result<ControlTransaction, ControlError> {
    let request = json!({"work":{"kind":"evaluate_sensor"},"evaluation":evaluation});
    let expires_at = evaluation.requested_at
        + TimeDelta::seconds(
            i64::from(evaluation.definition.timeout_seconds.get()) + SENSOR_WORK_GRACE_SECONDS,
        );
    let (transaction, _) = query(transaction,
        "INSERT INTO {prefix}location_work \
         (request_id,location_id,target,snapshot_id,generation,request_json,requested_by,requested_at,expires_at) \
         SELECT $1,$2,$3,snapshot_id,generation,$4,'system:sensor',$5,$6 FROM {prefix}snapshots WHERE snapshot_id=$7",
        vec![Parameter::Id(evaluation.evaluation_id), Parameter::Id(evaluation.location_id), Parameter::Text(evaluation.target.clone()),
            Parameter::Json(json!(request)), Parameter::Time(evaluation.requested_at),
            Parameter::Time(expires_at), Parameter::Id(evaluation.snapshot_id)]).await?;
    Ok(transaction)
}

pub(crate) async fn read_evaluation_result(
    transaction: ControlTransaction,
    evaluation: &AssetEvaluation,
) -> Result<(ControlTransaction, Option<SensorEvaluationOutcome>), ControlError> {
    let (transaction, work) =
        read_location_work::<SensorWork>(transaction, evaluation.evaluation_id).await?;
    let work = work.ok_or_else(|| ControlError::Invalid("sensor has no location work".into()))?;
    if work.result_json.is_none() {
        let expired = work.expires_at <= transaction.now;
        return Ok((
            transaction,
            expired.then_some(SensorEvaluationOutcome::Abandoned {
                reason: AbandonReason::Unanswered,
            }),
        ));
    }
    let result = work.result_json.ok_or(ControlError::Fenced(None))?;
    apply_sensor_result(transaction, evaluation, result.outcome).await
}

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
