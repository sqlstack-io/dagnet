use crate::sensors::models::{
    DueSensor, EventScope, NextEvent, SensorCursor, SensorEvaluationFact, SensorEvaluationOutcome,
    SensorEvaluationRequest,
};
use dagnet_store::store::errors::ControlError;
use dagnet_store::store::models::{ChangeKey, ControlTransaction};
use dagnet_store::store::types::Row;
use serde::{Serialize, de::DeserializeOwned};
use uuid::Uuid;
pub type SensorPage<E> = Result<(ControlTransaction, Option<NextEvent<E>>), ControlError>;
pub type Evaluation<D> = SensorEvaluationRequest<D, <D as Sensor>::Event>;
pub type LastAttempt<D> = Result<
    (
        SensorEvaluationFact<D, <D as Sensor>::Event>,
        Option<String>,
    ),
    String,
>;
/// Bind a published condition and its event sources to the scheduler's durable tick protocol.
pub trait Sensor: Clone + Eq + Serialize + DeserializeOwned + Send + Sync + 'static {
    type Event: Clone + Eq + Serialize + DeserializeOwned + Send + Sync;
    fn decode(row: Row) -> Result<DueSensor<Self>, ControlError>;
    fn listens(&self) -> bool;
    fn on_resume(&self) -> Option<crate::scheduler::models::SensorResume>;
    /// The status a deployment gives the sensor unless an operator overrode it.
    fn default_status(&self) -> crate::scheduler::models::TriggerStatus;
    fn backlog(
        &self,
        transaction: ControlTransaction,
        scope: EventScope<'_>,
        cursor: &SensorCursor,
    ) -> impl Future<
        Output = Result<(ControlTransaction, crate::sensors::models::PausedBacklog), ControlError>,
    > + Send;
    fn skip_unordered(
        &self,
        transaction: ControlTransaction,
        scope: EventScope<'_>,
    ) -> impl Future<Output = Result<ControlTransaction, ControlError>> + Send;
    fn interval(&self) -> chrono::TimeDelta;
    fn fingerprint(&self) -> Result<String, ControlError>;
    fn subject(event: &Self::Event) -> &str;
    /// The subject an abandoned request's evaluation row records; `None` records none.
    fn abandoned_subject(event: &Self::Event) -> Option<&str> {
        Some(Self::subject(event))
    }
    /// One line naming the event, as a person's sensor history shows it.
    fn summary(event: &Self::Event) -> String {
        Self::subject(event).to_owned()
    }
    /// How long one call of the function may take before its tick fails.
    fn timeout_seconds(&self) -> u32;
    fn trigger_change(id: Uuid) -> ChangeKey;
    fn next(
        &self,
        transaction: ControlTransaction,
        scope: EventScope<'_>,
        cursor: &SensorCursor,
    ) -> impl Future<Output = SensorPage<Self::Event>> + Send;
    fn dispatch(
        transaction: ControlTransaction,
        request: &Evaluation<Self>,
        rechecked: bool,
    ) -> impl Future<Output = Result<ControlTransaction, ControlError>> + Send;
    fn result(
        transaction: ControlTransaction,
        request: &Evaluation<Self>,
    ) -> impl Future<
        Output = Result<(ControlTransaction, Option<SensorEvaluationOutcome>), ControlError>,
    > + Send;
    fn delivered(
        transaction: ControlTransaction,
        request: &Evaluation<Self>,
    ) -> impl Future<Output = Result<ControlTransaction, ControlError>> + Send;
}
pub type AssetEvaluation = Evaluation<crate::sensors::models::AssetSensor>;

/// How a host queues the runs a sensor's function asked for, inside the tick's transaction.
pub trait SensorRuns: Sensor {
    /// The first requested job or job group the evaluated target doesn't publish, so the tick queues nothing.
    fn unknown_job(
        transaction: ControlTransaction,
        evaluation: &Evaluation<Self>,
        runs: &[crate::sensors::models::RequestedRun],
    ) -> impl Future<Output = Result<(ControlTransaction, Option<String>), ControlError>> + Send;
    /// Queue one requested run unless its run key already queued one, noting the run or its skip in `requests`.
    fn queue_run(
        transaction: ControlTransaction,
        evaluation: &Evaluation<Self>,
        run: &crate::sensors::models::RequestedRun,
        requests: crate::sensors::models::SensorRequests,
    ) -> impl Future<
        Output = Result<(ControlTransaction, crate::sensors::models::SensorRequests), ControlError>,
    > + Send;
}

/// The actions a person's sensor reads check beyond view.
pub trait SensorReadAccess: dagnet_auth::access::types::AccessAction {
    /// Shows what a sensor's function wrote and computed.
    const VIEW_EVIDENCE: Self;
    /// With `SENSOR_RESET_CURSOR`, lets a person turn a paused sensor on skipping what it missed.
    const TRIGGER_TOGGLE: Self;
    const SENSOR_RESET_CURSOR: Self;
}

/// An end of a failing streak: when its tick started, then why it failed, its event and that event's summary.
pub(crate) type StreakEnd = (
    chrono::DateTime<chrono::Utc>,
    (Option<String>, Option<String>, Option<String>),
);
