//! The open problems of one target, or every target, besides its state: late schedules, refused work, low calendars, trigger problems, skipped events and the host's own.

use uuid::Uuid;

use crate::acknowledgements::main::skipped_events::skipped_events;
use crate::acknowledgements::types::AcknowledgementHost;
use crate::api::main::machine::refused_targets::refused_targets;
use crate::health::main::{calendar_low::calendar_low, overdue_before::overdue_before};
use crate::location_health::models::ProblemFact;
use crate::location_health::types::HealthFact;
use crate::problems::_helpers::problem_targets::problem_targets;
use crate::problems::_helpers::trigger_problems::trigger_problems;
use crate::problems::models::{LowCalendar, RunningSchedule, ScopedProblems};
use crate::problems::types::{ProblemHost, ProblemScope};
use dagnet_store::store::errors::ControlError;
use dagnet_store::store::main::decode_row::decode_row;
use dagnet_store::store::main::query::query;
use dagnet_store::store::models::{ControlTransaction, Parameter};

/// `scope`'s problems, or every target's when `scope` is `None`, with the host's given the live targets.
pub(crate) async fn location_problems<A: AcknowledgementHost, H: ProblemHost>(
    transaction: ControlTransaction,
    host: &H,
    (scope, live): ProblemScope<'_, H::Report>,
) -> Result<(ControlTransaction, ScopedProblems<H::Problems>), ControlError> {
    let now = transaction.now;
    let within = |location_id: Uuid, target: &str| {
        scope.is_none_or(|(scoped, scoped_target)| scoped == location_id && scoped_target == target)
    };
    let (transaction, late_targets) = query(
        transaction,
        "SELECT DISTINCT t.location_id, t.target FROM {prefix}triggers t \
         JOIN {prefix}trigger_state s ON s.trigger_id=t.trigger_id \
         JOIN {prefix}locations l ON l.location_id=t.location_id \
         WHERE t.kind='schedule' AND s.status='running' AND t.removed_in_snapshot_id IS NULL \
         AND l.archived_at IS NULL AND s.next_due_at<$1",
        vec![Parameter::Time(overdue_before(now))],
    )
    .await?;
    let (transaction, schedules) = query(
        transaction,
        "SELECT t.trigger_id, t.name, t.location_id, l.name AS location_name, t.target, t.definition_json \
         FROM {prefix}triggers t JOIN {prefix}trigger_state s ON s.trigger_id=t.trigger_id \
         JOIN {prefix}locations l ON l.location_id=t.location_id \
         WHERE t.kind='schedule' AND s.status='running' AND t.removed_in_snapshot_id IS NULL \
         AND l.archived_at IS NULL ORDER BY l.name, t.target, t.name",
        vec![],
    )
    .await?;
    let (transaction, refused) = refused_targets(transaction).await?;
    let (transaction, triggers) = trigger_problems::<A, H::Fact>(transaction).await?;
    let (transaction, host_problems) = host.problems(transaction, (scope, live)).await?;
    let (transaction, skipped) = skipped_events::<A>(transaction).await?;
    let schedules: Vec<RunningSchedule<H::Trigger>> = schedules
        .into_iter()
        .map(decode_row)
        .collect::<Result<_, _>>()?;
    let mut low_calendars: Vec<LowCalendar> = Vec::new();
    for schedule in schedules {
        if !within(schedule.location_id, &schedule.target) {
            continue;
        }
        let Some(declared) = H::schedule(&schedule.definition_json)? else {
            continue;
        };
        let Some((refresh_at, horizon_end)) = calendar_low(&declared, now) else {
            continue;
        };
        low_calendars.push(LowCalendar {
            trigger_id: schedule.trigger_id,
            name: schedule.name,
            location_id: schedule.location_id,
            location_name: schedule.location_name,
            target: schedule.target,
            refresh_at,
            horizon_end,
            tier: H::Fact::from(ProblemFact::CalendarLow).problem_tier(),
        });
    }
    let problems = ScopedProblems {
        late_targets: problem_targets(late_targets, within)?,
        refused_targets: problem_targets(refused, within)?,
        low_calendars,
        triggers: crate::problems::models::TriggerProblems {
            skipped: triggers
                .skipped
                .into_iter()
                .filter(|trigger| within(trigger.location_id, &trigger.target))
                .collect(),
            rechecked: triggers
                .rechecked
                .into_iter()
                .filter(|sensor| within(sensor.location_id, &sensor.target))
                .collect(),
            dropped: triggers
                .dropped
                .into_iter()
                .filter(|calendar| within(calendar.location_id, &calendar.target))
                .collect(),
        },
        skipped_events: skipped
            .into_iter()
            .filter(|event| {
                scope.is_none()
                    || event
                        .location_id
                        .zip(event.target.as_deref())
                        .is_some_and(|(location_id, target)| within(location_id, target))
            })
            .collect(),
        host: host_problems,
    };
    Ok((transaction, problems))
}
