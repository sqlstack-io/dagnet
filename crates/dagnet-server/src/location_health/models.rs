use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

use crate::acknowledgements::models::ProblemTier;
use crate::location_health::types::HealthFact;

/// One report as the server received it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
pub struct Observation<R> {
    pub received_at: DateTime<Utc>,
    pub report: R,
}

/// Where a report falls in a location instance's life.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReportPhase {
    /// The instance's liveness row, which holds its newest heartbeat.
    CheckIn,
    /// A report that ends a load: a failed compile, or the check that follows a publication.
    LoadOutcome,
    /// The instance compiled a load and is sending it to the server.
    Publishing,
    /// Anything else.
    Other,
}

/// The open facts the server detects about a target, worst first; a host's own facts take these in the same order.
#[derive(
    Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, utoipa::ToSchema,
)]
#[serde(rename_all = "snake_case")]
pub enum ProblemFact {
    NotCheckingIn,
    /// The server has refused the location's work requests for over a minute, because it doesn't know the asking process; it clears once the target checks in.
    WorkRefused,
    /// A running schedule's next tick is more than 30 seconds late.
    ScheduleOverdue,
    /// A trigger is skipped because its stored job or pinned snapshot can't be read, or a sensor's check failed.
    TriggerSkipped,
    /// A running calendar's dates run out within a day.
    CalendarLow,
    /// A republish dropped a calendar's pending times.
    CalendarTimesDropped,
    /// A sensor is checked again from scratch because its last check can't be read.
    SensorRechecked,
    /// A stored event of the location can't be read, so webhook delivery or a platform sensor skipped it.
    EventSkipped,
    Healthy,
}

impl HealthFact for ProblemFact {
    fn tier(self) -> Option<ProblemTier> {
        match self {
            Self::Healthy => None,
            _ => Some(ProblemTier::NeedsAttention),
        }
    }
}

/// The newest load a location reported failing after the current publication.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
pub struct FailedDeploy<X> {
    pub git_revision: Option<String>,
    pub image_id: Option<String>,
    pub attempted_at: DateTime<Utc>,
    pub error: Option<String>,
    /// What the host adds about the failure.
    #[serde(flatten)]
    pub host: X,
}

/// A job or group asking for more of a job concurrency limit than this server's cap, so it runs alone in that job concurrency limit.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(deny_unknown_fields)]
pub struct JobConcurrencyCapWarning {
    pub job_key: String,
    pub kind: crate::runs::models::RunKind,
    pub job_concurrency_limit: String,
    pub amount: u32,
    pub cap: u32,
    /// Such as "job X takes 3 of job concurrency limit warehouse_heavy; this server caps it at 1, so it runs alone in that job concurrency limit".
    pub message: String,
}

/// Where the newest live instance of a target stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CurrentInstance {
    /// Its first load has not finished: judge nothing from earlier instances.
    Starting,
    /// Its first load compiled and is being sent to the server: judge nothing from earlier instances.
    Publishing,
    /// Its first load finished; its own reports from that load on are its health.
    Loaded(uuid::Uuid),
    /// The observations can't tell: an older location, or one whose start has left the history.
    Unknown,
}

/// A target's health verdict: its worst open fact and its tier, none when nothing is open.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
pub struct LocationVerdict<F> {
    pub fact: F,
    pub tier: Option<ProblemTier>,
}

impl<F: HealthFact> LocationVerdict<F> {
    /// The worst of `facts`; healthy when there are none.
    #[must_use]
    pub fn of(facts: impl IntoIterator<Item = F>) -> Self {
        let fact = facts
            .into_iter()
            .min()
            .unwrap_or_else(|| F::from(ProblemFact::Healthy));
        Self {
            fact,
            tier: fact.tier(),
        }
    }
}

/// The server's newest refusal of a location that runs another release than the server.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
pub struct ReleaseRefusal {
    pub refused_at: DateTime<Utc>,
    /// The refusal the location received, naming both releases.
    pub reason: String,
}
