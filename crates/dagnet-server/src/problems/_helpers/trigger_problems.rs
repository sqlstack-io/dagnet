//! Each trigger's live problems, all for the snapshot it is still published in.

use crate::acknowledgements::types::AcknowledgementHost;
use crate::events::models::PlatformEvent;
use crate::location_health::models::ProblemFact;
use crate::location_health::types::HealthFact;
use crate::problems::models::{
    DroppedCalendarTimes, RecheckedSensor, SkippedTrigger, TriggerProblems,
};
use crate::scheduler::models::PublishedTrigger;
use dagnet_store::store::errors::ControlError;
use dagnet_store::store::models::ControlTransaction;

/// Skipped until the location publishes again or, for a sensor, a later check completes; a sensor's re-check from scratch until it or a later check completes; and dropped calendar times until the next successful tick.
pub(crate) async fn trigger_problems<A: AcknowledgementHost, F: HealthFact>(
    transaction: ControlTransaction,
) -> Result<(ControlTransaction, TriggerProblems), ControlError> {
    let (transaction, events) = crate::scheduler::main::open_triggers::open_triggers::<
        A::LocationState,
        A::RunFailure,
    >(transaction)
    .await?;
    let tier = |fact: ProblemFact| F::from(fact).problem_tier();
    let mut problems: TriggerProblems = TriggerProblems::default();
    for (envelope, trigger) in events {
        let PublishedTrigger {
            trigger_id,
            name,
            location_id,
            location_name,
            target,
            ..
        } = trigger;
        let at = envelope.occurred_at;
        match envelope.payload.platform {
            PlatformEvent::TriggerSkipped { reason, .. } => problems.skipped.push(SkippedTrigger {
                trigger_id,
                name,
                location_id,
                location_name,
                target,
                skipped_at: at,
                reason,
                tier: tier(ProblemFact::TriggerSkipped),
            }),
            PlatformEvent::SensorRechecked { .. } => problems.rechecked.push(RecheckedSensor {
                trigger_id,
                name,
                location_id,
                location_name,
                target,
                rechecked_at: at,
                tier: tier(ProblemFact::SensorRechecked),
            }),
            PlatformEvent::CalendarTimesDropped { times, .. } => {
                problems.dropped.push(DroppedCalendarTimes {
                    trigger_id,
                    name,
                    location_id,
                    location_name,
                    target,
                    dropped_at: at,
                    times,
                    tier: tier(ProblemFact::CalendarTimesDropped),
                });
            }
            _ => {}
        }
    }
    Ok((transaction, problems))
}
