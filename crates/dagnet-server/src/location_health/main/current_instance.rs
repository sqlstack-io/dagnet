//! The newest location instance and whether its own first load has finished or is being published, from one target's observations.

use chrono::{DateTime, TimeDelta, Utc};
use uuid::Uuid;

use crate::location_health::constants::RECENT_HEALTH_LIMIT;
use crate::location_health::models::{CurrentInstance, Observation, ReportPhase};
use crate::location_health::types::LocationReport;
use crate::platform::constants::LOCATION_RETENTION_DAYS;

/// The newest live instance, by its time-ordered session ID, and whether its first load finished or is being published.
pub fn current_instance<R: LocationReport>(
    (own, read): (&[&Observation<R>], usize),
    (silence, now): (TimeDelta, DateTime<Utc>),
) -> CurrentInstance {
    let Some(session) = own
        .iter()
        .filter(|observation| observation.report.phase() == ReportPhase::CheckIn)
        .filter(|observation| now - observation.received_at <= silence)
        .map(|observation| observation.report.session_id())
        .max()
    else {
        return CurrentInstance::Unknown;
    };
    if own.iter().any(|observation| {
        observation.report.session_id() == session
            && observation.report.phase() == ReportPhase::LoadOutcome
    }) {
        return CurrentInstance::Loaded(session);
    }
    let Some(started) = session_started(session) else {
        return CurrentInstance::Unknown;
    };
    if !history_covers((own, read), (started, now)) {
        return CurrentInstance::Unknown;
    }
    if own.iter().any(|observation| {
        observation.report.session_id() == session
            && observation.report.phase() == ReportPhase::Publishing
    }) {
        CurrentInstance::Publishing
    } else {
        CurrentInstance::Starting
    }
}

/// When the process that made a time-ordered (v7) session ID started; none for other IDs.
fn session_started(session: Uuid) -> Option<DateTime<Utc>> {
    let (seconds, nanos) = session.get_timestamp()?.to_unix();
    DateTime::from_timestamp(i64::try_from(seconds).unwrap_or(i64::MAX), nanos)
}

/// Whether the history reaches back to `started`: none of the `read` observations was cut off, or an older one is kept.
fn history_covers<R: LocationReport>(
    (own, read): (&[&Observation<R>], usize),
    (started, now): (DateTime<Utc>, DateTime<Utc>),
) -> bool {
    if now - started > TimeDelta::days(LOCATION_RETENTION_DAYS) {
        return false;
    }
    read < RECENT_HEALTH_LIMIT
        || own.iter().any(|observation| {
            observation.report.phase() != ReportPhase::CheckIn && observation.received_at <= started
        })
}
