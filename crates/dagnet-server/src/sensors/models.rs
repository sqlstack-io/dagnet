use crate::scheduler::models::TriggerStatus;
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;
/// The events a paused sensor hasn't handled: what it catches up on, or skips, when it's turned on.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(deny_unknown_fields)]
pub struct PausedBacklog {
    /// Counted up to 1,000.
    pub events: usize,
    /// Whether counting stopped before the newest event, at 1,000 events or a bounded scan, so there may be more; `events` can then be 0.
    pub more: bool,
}

/// A run a sensor's function asked for; the key defaults to the event ID and the job.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(deny_unknown_fields)]
pub struct RequestedRun {
    pub job: String,
    pub run_key: String,
}

/// Storage order is authoritative even when a fact's occurrence time predates earlier pages.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SensorCursor {
    pub event_storage_id: i64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub custom: Option<String>,
}

/// What one call of a sensor's function returned; only the fenced scheduler applies it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(tag = "status", rename_all = "snake_case", deny_unknown_fields)]
pub enum SensorFunctionOutcome {
    /// The function returned `None`.
    Handled {
        cursor: Option<String>,
    },
    Skipped {
        cursor: Option<String>,
        reason: String,
    },
    Requested {
        cursor: Option<String>,
        runs: Vec<RequestedRun>,
    },
    /// The function raised: its traceback.
    Failed {
        error: String,
    },
    TimedOut,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
#[serde(bound(deserialize = "D: Deserialize<'de>, E: Deserialize<'de>"))]
pub struct SensorEvaluationRequest<D, E> {
    pub evaluation_id: Uuid,
    pub trigger_id: Uuid,
    /// The sensor's name, which the location finds its declaration by.
    pub sensor: String,
    pub location_id: Uuid,
    pub target: String,
    pub snapshot_id: Uuid,
    pub definition: D,
    pub definition_fingerprint: String,
    pub cursor: SensorCursor,
    /// The event the function is called with; `None` for a polling sensor.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub event: Option<E>,
    /// The cursor once the event is handled.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cursor_after: Option<SensorCursor>,
    pub epoch: i64,
    pub requested_at: DateTime<Utc>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "phase", rename_all = "snake_case", deny_unknown_fields)]
pub enum SensorEvaluationOutcome {
    Requested,
    /// The function returned: runs it started, requests the job's `skip` overlap dropped, or why it skipped.
    Completed {
        cursor: SensorCursor,
        run_ids: Vec<Uuid>,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        skipped: Vec<SkippedRequest>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        skip_reason: Option<String>,
        /// The operator who skipped the event instead of the function handling it; `skip_reason` is theirs.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        skipped_by: Option<String>,
    },
    /// The function raised, or asked for something the server refused; `error` explains it.
    Failed {
        code: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        error: Option<String>,
    },
    TimedOut,
    /// The tick ended unfinished; only `Unanswered` counts toward a failing sensor.
    Abandoned {
        reason: AbandonReason,
    },
}

/// Why a tick ended before its function's answer was committed.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum AbandonReason {
    /// The location didn't answer before the tick's work expired.
    Unanswered,
    /// The location replaced the work, as when it restarted.
    Superseded,
    /// The location published again while the tick ran.
    Republished,
    /// The sensor was paused while the tick ran.
    Paused,
    /// The sensor's cursor was reset or moved while the tick ran.
    CursorReset,
    /// Another scheduler took over while the tick ran.
    LeaderChanged,
    /// An operator skipped the tick's event while the tick was still out.
    Skipped,
}

/// A run key the sensor matched but did not queue: the job's overlap is `skip` and `active_run_id` was active.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SkippedRequest {
    pub run_key: String,
    pub active_run_id: Uuid,
}

/// The runs one evaluation queued and the requests it skipped, in request order.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SensorRequests {
    pub run_ids: Vec<Uuid>,
    pub skipped: Vec<SkippedRequest>,
}

impl<D, E> SensorEvaluationRequest<D, E> {
    /// The value the function sees as `ctx.cursor`: a polling sensor's own value; an event sensor's position belongs to the server.
    pub fn function_cursor(&self) -> Option<&str> {
        self.cursor
            .custom
            .as_deref()
            .filter(|_| self.event.is_none())
    }
}

impl SensorEvaluationOutcome {
    /// An unanswered call stays pending until the database clock reaches its deadline.
    #[must_use]
    pub fn unanswered(expires_at: DateTime<Utc>, now: DateTime<Utc>) -> Option<Self> {
        (expires_at <= now).then_some(Self::Abandoned {
            reason: AbandonReason::Unanswered,
        })
    }

    pub const COMPLETED: &'static str = "completed";
    pub const ABANDONED: &'static str = "abandoned";

    #[must_use]
    pub const fn phase(&self) -> &'static str {
        match self {
            Self::Requested => "requested",
            Self::Completed { .. } => "completed",
            Self::Failed { .. } => "failed",
            Self::TimedOut => "timed_out",
            Self::Abandoned { .. } => "abandoned",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SensorEvaluationFact<D, E> {
    pub request: SensorEvaluationRequest<D, E>,
    pub outcome: SensorEvaluationOutcome,
}

/// What the newest tick leaves for the next: resume it, wait until a time, or go ahead; `Recheck` goes ahead because the newest tick no longer decodes.
#[derive(Debug)]
pub enum PreviousTick<D, E> {
    Resume(Box<SensorEvaluationRequest<D, E>>),
    Wait(DateTime<Utc>),
    Proceed,
    Recheck,
}

#[derive(Debug, Deserialize)]
pub struct DueSensor<D> {
    pub trigger_id: Uuid,
    pub name: String,
    pub location_id: Uuid,
    pub target: String,
    pub snapshot_id: Uuid,
    pub definition_json: D,
    pub status: TriggerStatus,
}

/// Where a sensor reads events: its trigger, location, target and snapshot, and the UI origin run links start with.
#[derive(Clone, Copy, Debug)]
pub struct EventScope<'a> {
    pub trigger_id: Uuid,
    pub location_id: Uuid,
    pub target: &'a str,
    pub snapshot_id: Uuid,
    pub origin: Option<&'a str>,
}

/// The oldest event a sensor has not handled, or how far its cursor may move without one.
#[derive(Debug)]
pub enum NextEvent<E> {
    Found {
        event: Box<E>,
        cursor_after: SensorCursor,
    },
    /// No matching event: the cursor past what was read, and whether more remains to read now.
    Nothing { cursor: SensorCursor, more: bool },
}
/// Which way a condition reads its events: forward after a cursor position, or back from before one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Direction {
    After(i64),
    Before(i64),
}

/// The matching events one page held, at most the limit asked for, in reading order.
#[derive(Debug)]
pub struct Scanned<E> {
    pub events: Vec<E>,
    /// The position of the last row read: the last match when the limit stopped the read.
    pub last: Option<i64>,
    /// Whether the page was full, so more may follow.
    pub full: bool,
    /// Rows of a kind the sensor watches that can't be read, passed over in reading order.
    pub unreadable: Vec<crate::events::models::UnreadableRow>,
}
impl<E> Default for Scanned<E> {
    fn default() -> Self {
        Self {
            events: Vec::new(),
            last: None,
            full: false,
            unreadable: Vec::new(),
        }
    }
}
impl<E> Scanned<E> {
    pub fn next_event(mut self, cursor: &SensorCursor) -> NextEvent<E> {
        let after = SensorCursor {
            event_storage_id: self.last.unwrap_or(cursor.event_storage_id),
            ..cursor.clone()
        };
        match self.events.pop() {
            Some(event) => NextEvent::Found {
                event: Box::new(event),
                cursor_after: after,
            },
            None => NextEvent::Nothing {
                cursor: after,
                more: self.full,
            },
        }
    }
}
impl Direction {
    /// The predicate and order a page reads `column` in, with the position as parameter `$index`.
    pub fn page_clause(
        self,
        column: &str,
        index: usize,
    ) -> (String, dagnet_store::store::models::Parameter) {
        match self {
            Direction::After(position) => (
                format!("{column}>${index} ORDER BY {column}"),
                dagnet_store::store::models::Parameter::Integer(position),
            ),
            Direction::Before(position) => (
                format!("{column}<${index} ORDER BY {column} DESC"),
                dagnet_store::store::models::Parameter::Integer(position),
            ),
        }
    }
}

/// A sensor: the function the location runs, and the condition that wakes it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(deny_unknown_fields)]
pub struct AssetSensor {
    pub description: String,
    /// `None` polls every `minimum_interval_seconds`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub when: Option<serde_json::Value>,
    /// The decorated function's name, such as `orders_failed`.
    pub function: String,
    pub code_hash: String,
    #[schema(value_type = u32, minimum = 1)]
    pub minimum_interval_seconds: std::num::NonZeroU32,
    /// How long one call of the function may take before its tick fails.
    #[schema(value_type = u32, minimum = 1)]
    pub timeout_seconds: std::num::NonZeroU32,
    #[serde(default)]
    pub default_status: TriggerStatus,
    /// What a paused sensor does with the events that arrived while it was paused when it's turned on; `None` asks the operator.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub on_resume: Option<crate::scheduler::models::SensorResume>,
    /// The targets the declaration is limited to; empty for every target.
    #[serde(default, skip_serializing_if = "std::collections::BTreeSet::is_empty")]
    pub targets: std::collections::BTreeSet<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub declared_at: Option<crate::declarations::models::DeclaredAt>,
}

#[derive(Debug, Deserialize)]
pub struct SensorWork {
    pub request_json: SensorTask,
    pub result_json: Option<SensorAnswer>,
    pub expires_at: DateTime<Utc>,
}
#[derive(Debug, Deserialize)]
pub struct SensorTask {
    pub evaluation: crate::sensors::types::AssetEvaluation,
}
#[derive(Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct SensorAnswer {
    pub session_id: Uuid,
    pub claim_id: Uuid,
    pub outcome: SensorFunctionOutcome,
}

#[derive(Debug, Serialize, Deserialize, PartialEq, Eq)]
pub(crate) struct SensorHeartbeat {
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub calendar_renewal: bool,
    pub session_id: Uuid,
    pub event_id: Uuid,
    pub target: String,
}

/// A sensor's committed position and recent checks, for a person who may list the target.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
pub struct PersonSensorState {
    /// Absent until the sensor first commits a cursor.
    pub cursor: Option<PersonSensorCursor>,
    /// Fingerprint of the published definition; a check with another one ran older code.
    pub definition_fingerprint: String,
    /// Newest first.
    pub evaluations: Vec<PersonSensorEvaluation>,
    /// Runs the sensor requested, by run key, newest first.
    pub run_requests: Vec<PersonSensorRunRequest>,
    /// Present while the latest ticks fail.
    pub failing: Option<SensorFailing>,
    /// Present while the sensor is paused: what turning it on would catch up on or skip.
    pub paused: Option<PausedSensor>,
}

/// What a person sees of a paused sensor: its backlog, when an operator paused it, and its `on_resume`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
pub struct PausedSensor {
    pub backlog: PausedBacklog,
    /// When an operator paused it; `None` when its code pauses it.
    pub paused_at: Option<DateTime<Utc>>,
    pub on_resume: Option<crate::scheduler::models::SensorResume>,
    /// Whether the reader may choose to skip: they hold trigger.toggle and sensor.reset_cursor on every node of the target.
    pub can_skip: bool,
}

/// The event position a condition reads from, and a polling sensor's own value after secret redaction; the value needs view.evidence.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
pub struct PersonSensorCursor {
    pub event_storage_id: i64,
    pub custom: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
pub struct PersonSensorEvaluation {
    pub evaluation_id: Uuid,
    /// The latest phase: `requested` alone means the tick is in flight; otherwise `completed`, `failed`, `timed_out` or `abandoned`.
    pub phase: String,
    /// What the function did: `handled`, `skipped`, `started`, `failed`, `timed_out`, `abandoned`, or `running` while in flight.
    pub outcome: String,
    pub requested_at: DateTime<Utc>,
    pub finished_at: Option<DateTime<Utc>>,
    pub cursor_before: PersonSensorCursor,
    /// Present when the tick completed.
    pub cursor_after: Option<PersonSensorCursor>,
    /// The event the function was called with; absent for a polling sensor.
    pub event_id: Option<String>,
    pub event_summary: Option<String>,
    /// The runs the tick started.
    pub run_ids: Vec<Uuid>,
    /// Why the function skipped, redacted; needs view.evidence.
    pub skip_reason: Option<String>,
    /// The failure code of a failed tick.
    pub failure_code: Option<String>,
    /// The traceback or refusal of a failed tick, redacted; needs view.evidence.
    pub error: Option<String>,
    /// For each requested run the job's `skip` overlap dropped, the run that was active.
    pub skipped_for: Vec<Uuid>,
    /// Why an abandoned tick ended before its answer was committed.
    pub abandoned_because: Option<AbandonReason>,
    /// The operator who skipped the tick's event, so the function wasn't called.
    pub skipped_by: Option<String>,
    /// Why the tick's details are missing: an earlier release recorded them in a form this one can't read.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unreadable: Option<String>,
    pub definition_fingerprint: String,
}

/// A sensor whose latest ticks failed: since when, and the event it is stuck on.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
pub struct SensorFailing {
    /// Why the newest failing tick failed, when the function gave no error, as for a location that didn't answer.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
    /// When the first of the failed ticks since the last good one started.
    pub since: DateTime<Utc>,
    pub failed_ticks: usize,
    /// The event the failed ticks were called with; absent for a polling sensor.
    pub event_id: Option<String>,
    pub event_summary: Option<String>,
}

/// A run key is redacted and withheld like the custom cursor it usually derives from: empty without view.evidence.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
pub struct PersonSensorRunRequest {
    pub run_key: String,
    pub run_id: Uuid,
    pub evaluation_id: Uuid,
    pub queued_at: DateTime<Utc>,
    pub status: crate::groups::models::RunStatus,
}

/// A published sensor with its committed state.
#[derive(Debug, Deserialize)]
#[serde(bound(deserialize = "S: serde::de::DeserializeOwned"))]
pub(crate) struct StoredSensor<S> {
    pub(crate) definition_json: S,
    pub(crate) cursor_json: Option<SensorCursor>,
    pub(crate) status: Option<TriggerStatus>,
    pub(crate) snapshot_id: Uuid,
}

/// One recorded phase of a sensor check; its columns always read, its fact may be in an earlier release's form.
#[derive(Debug, Deserialize)]
pub(crate) struct StoredEvaluationEvent {
    pub(crate) evaluation_id: Uuid,
    pub(crate) phase: String,
    pub(crate) occurred_at: DateTime<Utc>,
    pub(crate) subject_event_id: Option<String>,
    pub(crate) fact_json: serde_json::Value,
}

/// One recorded phase of a current sensor's newest tick, with the sensor it belongs to.
#[derive(Debug, Deserialize)]
pub(crate) struct NewestTickEvent {
    pub(crate) trigger_id: Uuid,
    #[serde(flatten)]
    pub(crate) event: StoredEvaluationEvent,
}

/// A run one of those newest ticks requested.
#[derive(Debug, Deserialize)]
pub(crate) struct NewestRunRequest {
    pub(crate) run_id: Uuid,
    pub(crate) evaluation_id: Uuid,
}

/// A run key the sensor requested and the run it made.
#[derive(Debug, Deserialize)]
pub(crate) struct StoredRunRequest {
    pub(crate) run_key: String,
    pub(crate) run_id: Uuid,
    pub(crate) evaluation_id: Uuid,
    pub(crate) queued_at: DateTime<Utc>,
    pub(crate) status: crate::groups::models::RunStatus,
}
use dagnet_store::store::errors::ControlError;
use dagnet_store::store::main::query::query;
use dagnet_store::store::models::{ControlTransaction, Parameter};
impl SensorRequests {
    /// Append the existing ID to the evaluation's results if this request was already queued.
    pub(crate) async fn reuse_existing(
        &mut self,
        transaction: ControlTransaction,
        trigger_id: Uuid,
        run: &RequestedRun,
    ) -> Result<(ControlTransaction, bool), ControlError> {
        let (transaction, rows) = query(
        transaction,
        "SELECT run_id FROM {prefix}run_requests WHERE trigger_id=$1 AND job_key=$2 AND run_key=$3",
        vec![
            Parameter::Id(trigger_id),
            Parameter::Text(run.job.clone()),
            Parameter::Text(run.run_key.clone()),
        ],
    )
    .await?;
        let Some(row) = rows.into_iter().next() else {
            return Ok((transaction, false));
        };
        self.run_ids.push(
            serde_json::from_value(row["run_id"].clone())
                .map_err(|error| ControlError::Invalid(error.to_string()))?,
        );
        Ok((transaction, true))
    }

    /// Apply overlap policy and record the key only after the host queues the run in this transaction.
    pub async fn queue<D, E, F>(
        mut self,
        transaction: ControlTransaction,
        (evaluation, run, overlap): (
            &SensorEvaluationRequest<D, E>,
            &RequestedRun,
            crate::declarations::models::Overlap,
        ),
        enqueue: impl FnOnce(ControlTransaction, Uuid) -> F,
    ) -> Result<(ControlTransaction, Self), ControlError>
    where
        F: Future<Output = Result<ControlTransaction, ControlError>>,
    {
        let (run_key, job_key) = (run.run_key.as_str(), run.job.as_str());
        let (transaction, active) = if overlap.is_queue() {
            (transaction, None)
        } else {
            crate::scheduler::main::active_job_run::active_job_run(
                transaction,
                (evaluation.location_id, &evaluation.target, job_key),
            )
            .await?
        };
        if let Some(active_run_id) = active {
            self.skipped.push(SkippedRequest {
                run_key: run_key.into(),
                active_run_id,
            });
            return Ok((transaction, self));
        }
        let run_id = Uuid::new_v5(
            &evaluation.trigger_id,
            format!("{job_key}\u{0}{run_key}").as_bytes(),
        );
        let transaction = enqueue(transaction, run_id).await?;
        let (transaction, _) = query(transaction,
        "INSERT INTO {prefix}run_requests (trigger_id,job_key,run_key,evaluation_id,run_id) VALUES ($1,$2,$3,$4,$5)",
        vec![Parameter::Id(evaluation.trigger_id), Parameter::Text(job_key.into()), Parameter::Text(run_key.into()), Parameter::Id(evaluation.evaluation_id), Parameter::Id(run_id)]).await?;
        self.run_ids.push(run_id);
        Ok((transaction, self))
    }
}
