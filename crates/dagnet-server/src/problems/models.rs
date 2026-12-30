use std::collections::BTreeSet;

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::acknowledgements::models::{ProblemTier, SkippedEvent};
use crate::events::models::ServerCheckIn;
use crate::health::models::FailingForwarding;
use crate::location_health::models::Observation;
use crate::platform::models::SnapshotRecord;

/// Problems derived from live state when read; nothing here is stored.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
pub struct PlatformProblems<S, E> {
    pub scheduler_leader: bool,
    /// When the last scheduler lease ran out, or will run out; absent until a server first leads.
    pub scheduler_lease_expires_at: Option<DateTime<Utc>>,
    /// The server that holds, or last held, the scheduler lease; absent until a server first leads.
    #[serde(default)]
    pub scheduler_lease_holder: Option<Uuid>,
    /// How many times a server has taken the lease; absent until a server first leads.
    #[serde(default)]
    pub scheduler_lease_epoch: Option<i64>,
    /// Servers that checked in within the last few minutes, newest first.
    #[serde(default)]
    pub servers: Vec<ServerCheckIn>,
    pub broken_locations: Vec<BrokenLocation>,
    /// Checking-in locations whose latest report says they are failing.
    #[serde(default)]
    pub failing_locations: Vec<FailingLocation<S>>,
    /// The host's own problems.
    #[serde(flatten)]
    pub host: E,
    /// This server's event webhooks that can't deliver, until one delivers again.
    #[serde(default)]
    pub failing_forwarding: Vec<FailingForwarding>,
    pub overdue_ticks: Vec<OverdueTick>,
    /// Running calendar schedules whose dates run out within a day.
    #[serde(default)]
    pub low_calendars: Vec<LowCalendar>,
    /// Renewal progress for visible running calendars, including healthy ones.
    #[serde(default)]
    pub calendar_renewals: Vec<CalendarProgress>,
    /// Triggers skipped because their stored job or pinned snapshot can't be read, until their location publishes again.
    #[serde(default)]
    pub skipped_triggers: Vec<SkippedTrigger>,
    /// Calendars whose pending times a republish dropped, until their next successful tick.
    #[serde(default)]
    pub dropped_calendar_times: Vec<DroppedCalendarTimes>,
    /// Sensors checked again from scratch because their last check can't be read, until a check completes.
    #[serde(default)]
    pub rechecked_sensors: Vec<RecheckedSensor>,
    /// Stored events webhook delivery or a platform sensor skipped because this server can't read them, while they are kept and still can't be read.
    #[serde(default)]
    pub skipped_events: Vec<SkippedEvent>,
}

/// A calendar whose pending past-due times a republish dropped, because its previous definition can't be read; it clears at its next successful tick.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
pub struct DroppedCalendarTimes {
    pub trigger_id: Uuid,
    pub name: String,
    pub location_id: Uuid,
    pub location_name: String,
    pub target: String,
    pub dropped_at: DateTime<Utc>,
    /// The times that were due by the republish but never ticked, oldest first.
    pub times: Vec<DateTime<Utc>>,
    /// Always `needs_attention`.
    pub tier: ProblemTier,
}

/// A sensor whose last check, recorded by an earlier release, can't be read, so it is checked again from scratch; it clears once a check completes.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
pub struct RecheckedSensor {
    pub trigger_id: Uuid,
    pub name: String,
    pub location_id: Uuid,
    pub location_name: String,
    pub target: String,
    pub rechecked_at: DateTime<Utc>,
    /// Always `needs_attention`.
    pub tier: ProblemTier,
}

/// A trigger the scheduler skips because its stored job or pinned snapshot can't be read, or a sensor whose check failed; it clears once its location publishes again or, for a sensor, a later check completes.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
pub struct SkippedTrigger {
    pub trigger_id: Uuid,
    pub name: String,
    pub location_id: Uuid,
    pub location_name: String,
    pub target: String,
    /// When it was first skipped for this snapshot.
    pub skipped_at: DateTime<Utc>,
    pub reason: String,
    /// Always `needs_attention`.
    pub tier: ProblemTier,
}

/// Calendar timing only. The callback, source and raw errors stay private.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
pub struct CalendarProgress {
    pub trigger_id: Uuid,
    pub name: String,
    pub location_id: Uuid,
    pub location_name: String,
    pub target: String,
    pub generation: i64,
    pub evaluated_through: DateTime<Utc>,
    pub refresh_at: DateTime<Utc>,
    pub next_due_at: Option<DateTime<Utc>>,
    pub horizon_end: Option<DateTime<Utc>>,
    pub renewed_at: Option<DateTime<Utc>>,
    pub pending_since: Option<DateTime<Utc>>,
    pub recent_heartbeat: Option<DateTime<Utc>>,
    pub failure: Option<String>,
    pub retry_at: Option<DateTime<Utc>>,
}

/// A running calendar schedule whose last date is at most a day away, or which has none left.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
pub struct LowCalendar {
    pub trigger_id: Uuid,
    pub name: String,
    pub location_id: Uuid,
    pub location_name: String,
    pub target: String,
    /// When the location next works out the calendar's dates.
    pub refresh_at: DateTime<Utc>,
    /// The calendar's last date; absent when none are left.
    pub horizon_end: Option<DateTime<Utc>>,
    /// Always `needs_attention`.
    pub tier: ProblemTier,
}

/// Every instance of this location target has missed two check-ins.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
pub struct BrokenLocation {
    pub location_id: Uuid,
    pub location_name: String,
    pub target: String,
    pub last_seen_at: DateTime<Utc>,
    /// The host's tier for a target that stopped checking in.
    pub tier: ProblemTier,
}

/// A checking-in location whose latest report says it is failing, and what it serves instead.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
pub struct FailingLocation<S> {
    pub location_id: Uuid,
    pub location_name: String,
    pub target: String,
    pub state: S,
    /// When the failure was reported.
    pub failed_at: DateTime<Utc>,
    /// What failed, redacted; absent when an older location reported no text.
    pub error: Option<String>,
    /// The snapshot the target serves; absent before its first publication.
    pub serving: Option<SnapshotRecord>,
    /// Whether the failure stops runs, by the host's tier of `state`.
    pub tier: ProblemTier,
}

/// A running schedule whose next tick is more than 30 seconds late.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
pub struct OverdueTick {
    pub trigger_id: Uuid,
    pub name: String,
    pub location_id: Uuid,
    pub location_name: String,
    pub target: String,
    pub scheduled_for: DateTime<Utc>,
    /// Always `needs_attention`.
    pub tier: ProblemTier,
}

/// A location target that checked in recently, with its newest observations.
#[derive(Clone, Debug)]
pub struct LiveTarget<R> {
    pub location_id: Uuid,
    pub location_name: String,
    pub target: String,
    pub observations: Vec<Observation<R>>,
}

/// The open problems of one target, or every target, besides its state: the server's and the host's.
#[derive(Debug, Default)]
pub(crate) struct ScopedProblems<P> {
    pub(crate) late_targets: BTreeSet<(Uuid, String)>,
    pub(crate) refused_targets: BTreeSet<(Uuid, String)>,
    pub(crate) low_calendars: Vec<LowCalendar>,
    pub(crate) triggers: TriggerProblems,
    pub(crate) skipped_events: Vec<SkippedEvent>,
    pub(crate) host: P,
}

/// The live trigger problems, each list with its own withdrawal.
#[derive(Debug, Default)]
pub(crate) struct TriggerProblems {
    pub(crate) skipped: Vec<SkippedTrigger>,
    pub(crate) rechecked: Vec<RecheckedSensor>,
    pub(crate) dropped: Vec<DroppedCalendarTimes>,
}

/// A location target named by a problem query.
#[derive(Debug, Deserialize)]
pub(crate) struct ProblemTarget {
    pub(crate) location_id: Uuid,
    pub(crate) target: String,
}

/// A running schedule of a live location, with its stored definition.
#[derive(Debug, Deserialize)]
pub(crate) struct RunningSchedule<T> {
    pub(crate) trigger_id: Uuid,
    pub(crate) name: String,
    pub(crate) location_id: Uuid,
    pub(crate) location_name: String,
    pub(crate) target: String,
    pub(crate) definition_json: T,
}

/// A live location target, as the query reads it.
#[derive(Debug, Deserialize)]
pub(crate) struct LiveRow {
    pub(crate) location_id: Uuid,
    pub(crate) location_name: String,
    pub(crate) target: String,
}

/// Every open problem the scan found, before anyone's access is checked.
#[derive(Debug)]
pub(crate) struct ProblemScan<S, P> {
    pub(crate) calendar_renewals: Vec<CalendarProgress>,
    pub(crate) now: DateTime<Utc>,
    pub(crate) lease: Option<dagnet_control::scheduler::models::SchedulerLease>,
    pub(crate) servers: Vec<ServerCheckIn>,
    pub(crate) broken: Vec<BrokenLocation>,
    pub(crate) failing: Vec<FailingLocation<S>>,
    pub(crate) scoped: ScopedProblems<P>,
}

/// A target's health as people read it: its state, computed only here, and the newest observations it was computed from.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
pub struct PersonLocationHealth<S, F, E, R, D> {
    pub state: S,
    /// The target's health as every page shows it: its worst open fact, and whether it stops runs.
    pub verdict: crate::location_health::models::LocationVerdict<F>,
    /// What the host shows of the target besides.
    #[serde(flatten)]
    pub host: E,
    /// Newest first, with this server's job concurrency cap warning on the current snapshot.
    pub observations: Vec<Observation<R>>,
    /// Why the server refused the location since its last check-in: it runs another release; absent once it checks in again.
    pub release_refusal: Option<crate::location_health::models::ReleaseRefusal>,
    pub failed_deploy: Option<crate::location_health::models::FailedDeploy<D>>,
}

impl<P> ScopedProblems<P> {
    /// The fact of each kind of problem open here, the host's included, for a target's verdict.
    #[must_use]
    pub(crate) fn facts<F: crate::location_health::types::HealthFact>(&self) -> Vec<F>
    where
        P: crate::problems::types::HostProblems<F>,
    {
        [
            (
                !self.refused_targets.is_empty(),
                crate::location_health::models::ProblemFact::WorkRefused,
            ),
            (
                !self.late_targets.is_empty(),
                crate::location_health::models::ProblemFact::ScheduleOverdue,
            ),
            (
                !self.triggers.skipped.is_empty(),
                crate::location_health::models::ProblemFact::TriggerSkipped,
            ),
            (
                !self.low_calendars.is_empty(),
                crate::location_health::models::ProblemFact::CalendarLow,
            ),
            (
                !self.triggers.dropped.is_empty(),
                crate::location_health::models::ProblemFact::CalendarTimesDropped,
            ),
            (
                !self.triggers.rechecked.is_empty(),
                crate::location_health::models::ProblemFact::SensorRechecked,
            ),
            (
                !self.skipped_events.is_empty(),
                crate::location_health::models::ProblemFact::EventSkipped,
            ),
        ]
        .into_iter()
        .filter_map(|(open, fact)| open.then_some(F::from(fact)))
        .chain(self.host.facts())
        .collect()
    }
}

impl<F> crate::problems::types::HostProblems<F> for crate::node_states::models::NoExtra {
    fn targets(&self) -> BTreeSet<(Uuid, String)> {
        BTreeSet::new()
    }
    fn retain(&mut self, _: &BTreeSet<(Uuid, String)>) {}
    fn facts(&self) -> Vec<F> {
        Vec::new()
    }
}
