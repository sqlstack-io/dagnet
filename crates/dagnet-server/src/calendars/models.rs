use crate::declarations::models::TriggerDefinition;
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

/// Only a host that can evaluate this callback publishes a renewal declaration.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CalendarRenewal {
    pub callback: String,
    pub evaluated_through: DateTime<Utc>,
    pub horizon_seconds: u32,
}

impl CalendarRenewal {
    pub(crate) fn validate(
        &self,
        definition: &TriggerDefinition,
    ) -> Result<(), dagnet_store::store::errors::ControlError> {
        use dagnet_control::scheduler::{constants::MAX_TICKS_PER_BATCH, models::Schedule};
        use dagnet_store::store::errors::ControlError;
        let Schedule::Calendar { times, refresh_at } = &definition.schedule else {
            return Err(ControlError::Invalid("Only calendars can renew".into()));
        };
        if self.callback.trim().is_empty()
            || self.horizon_seconds == 0
            || self
                .evaluated_through
                .checked_add_signed(chrono::Duration::seconds(i64::from(self.horizon_seconds)))
                .is_none()
            || *refresh_at >= self.evaluated_through
            || times.len() > MAX_TICKS_PER_BATCH
            || times.last().is_some_and(|t| *t >= self.evaluated_through)
        {
            return Err(ControlError::Invalid(
                "Expected a callback, a positive horizon and calendar times and refresh before the coverage end".into(),
            ));
        }
        Ok(())
    }
}

/// Full recovery point. Failed requests never replace this fact.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub(crate) struct Checkpoint {
    pub(crate) renewal: CalendarRenewal,
    pub(crate) definition: TriggerDefinition,
    pub(crate) manifest_digest: String,
    pub(crate) activated_at: DateTime<Utc>,
}

impl Checkpoint {
    /// Calendar JSON retains nanoseconds. Both stores persist the tick cursor in microseconds.
    pub(crate) fn discard_consumed(&mut self, cursor: Option<DateTime<Utc>>) {
        if let Some(cursor) = cursor
            && let dagnet_control::scheduler::models::Schedule::Calendar { times, .. } =
                &mut self.definition.schedule
        {
            times.retain(|date| date.timestamp_micros() > cursor.timestamp_micros());
        }
    }
}

#[derive(Debug, Deserialize)]
pub(crate) struct ServingInterval {
    pub(crate) started_at: DateTime<Utc>,
    pub(crate) ended_at: DateTime<Utc>,
}

#[derive(Debug, Deserialize)]
pub(crate) struct Accepted {
    pub(crate) checkpoint_json: Checkpoint,
}

/// A half-open UTC interval. The location must verify both the code and its environment.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct CalendarRequest {
    pub request_id: Uuid,
    pub trigger_id: Uuid,
    pub snapshot_id: Uuid,
    pub activation: Uuid,
    pub manifest_digest: String,
    pub environment_hash: String,
    pub callback: String,
    pub refresh_at: DateTime<Utc>,
    pub start: DateTime<Utc>,
    pub end: DateTime<Utc>,
    pub expires_at: DateTime<Utc>,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(tag = "outcome", rename_all = "snake_case", deny_unknown_fields)]
pub enum CalendarAnswer {
    Completed {
        times: Vec<DateTime<Utc>>,
        evaluated_through: DateTime<Utc>,
        refresh_at: DateTime<Utc>,
    },
    CallbackFailed,
    SourceUnavailable,
    Unsupported,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CalendarReply {
    pub request: CalendarRequest,
    pub answer: CalendarAnswer,
}

#[derive(Debug, Deserialize)]
pub(crate) struct Pending {
    pub(crate) retry_at: Option<DateTime<Utc>>,
    pub(crate) request_json: CalendarRequest,
    pub(crate) attempt: i64,
    pub(crate) outcome: Option<String>,
}

#[derive(Debug, Deserialize)]
pub(crate) struct Live {
    pub(crate) trigger_id: Uuid,
    pub(crate) snapshot_id: Uuid,
    pub(crate) location_id: Uuid,
    pub(crate) target: String,
    pub(crate) environment_hash: String,
    pub(crate) activation: Uuid,
    pub(crate) checkpoint_json: Checkpoint,
    pub(crate) started_at: DateTime<Utc>,
    pub(crate) last_tick_for: Option<DateTime<Utc>>,
    pub(crate) status_override: Option<crate::scheduler::models::TriggerStatus>,
}
