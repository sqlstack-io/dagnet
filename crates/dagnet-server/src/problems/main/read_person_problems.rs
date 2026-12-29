//! People see the scheduler's state and stored events nothing could read, and broken locations, late ticks, low calendars, skipped triggers, re-checked sensors and the host's problems only for targets they list.

use uuid::Uuid;

use crate::acknowledgements::types::AcknowledgementHost;
use crate::api::models::DefaultRole;
use crate::location_health::models::ProblemFact;
use crate::location_health::types::HealthFact;
use crate::problems::_helpers::late_ticks::late_ticks;
use crate::problems::_helpers::listed_targets::{listed_targets, named_targets};
use crate::problems::_helpers::scan_problems::scan_problems;
use crate::problems::models::PlatformProblems;
use crate::problems::types::{HostProblems, ProblemHost};
use dagnet_auth::access::types::AmbientGrant;
use dagnet_store::store::errors::ControlError;
use dagnet_store::store::models::ControlStore;

/// Access is checked per target before that target's late ticks are read, so one target cannot crowd out another; the caller adds this server's failing webhooks.
pub async fn read_person_problems<A: AcknowledgementHost, H: ProblemHost>(
    store: &ControlStore,
    host: &H,
    principal_id: Uuid,
    default_role: DefaultRole,
) -> Result<PlatformProblems<H::State, H::Problems>, ControlError>
where
    DefaultRole: AmbientGrant<A>,
{
    let scan = scan_problems::<A, H>(store, host).await?;
    let listed = listed_targets::<A>(
        store,
        named_targets::<_, _, H::Fact>(&scan),
        (principal_id, default_role),
    )
    .await?;
    let late = H::Fact::from(ProblemFact::ScheduleOverdue).problem_tier();
    let overdue_ticks = late_ticks(
        store,
        scan.scoped.late_targets.intersection(&listed),
        (scan.now, late),
    )
    .await?;
    let shown = |scope: (Uuid, &String)| listed.contains(&(scope.0, scope.1.clone()));
    let mut host_problems = scan.scoped.host;
    host_problems.retain(&listed);
    Ok(PlatformProblems {
        scheduler_leader: scan
            .lease
            .as_ref()
            .is_some_and(|lease| lease.expires_at > scan.now),
        scheduler_lease_expires_at: scan.lease.as_ref().map(|lease| lease.expires_at),
        scheduler_lease_holder: scan.lease.as_ref().map(|lease| lease.holder),
        scheduler_lease_epoch: scan.lease.map(|lease| lease.epoch),
        servers: scan.servers,
        overdue_ticks,
        broken_locations: scan
            .broken
            .into_iter()
            .filter(|location| shown((location.location_id, &location.target)))
            .collect(),
        failing_locations: scan
            .failing
            .into_iter()
            .filter(|location| shown((location.location_id, &location.target)))
            .collect(),
        host: host_problems,
        failing_forwarding: Vec::new(),
        calendar_renewals: scan
            .calendar_renewals
            .into_iter()
            .filter(|calendar| shown((calendar.location_id, &calendar.target)))
            .collect(),
        low_calendars: scan
            .scoped
            .low_calendars
            .into_iter()
            .filter(|calendar| shown((calendar.location_id, &calendar.target)))
            .collect(),
        skipped_triggers: scan
            .scoped
            .triggers
            .skipped
            .into_iter()
            .filter(|trigger| shown((trigger.location_id, &trigger.target)))
            .collect(),
        rechecked_sensors: scan
            .scoped
            .triggers
            .rechecked
            .into_iter()
            .filter(|sensor| shown((sensor.location_id, &sensor.target)))
            .collect(),
        dropped_calendar_times: scan
            .scoped
            .triggers
            .dropped
            .into_iter()
            .filter(|calendar| shown((calendar.location_id, &calendar.target)))
            .collect(),
        skipped_events: scan
            .scoped
            .skipped_events
            .into_iter()
            .filter(|event| {
                event
                    .location_id
                    .zip(event.target.clone())
                    .is_none_or(|scope| listed.contains(&scope))
            })
            .collect(),
    })
}
