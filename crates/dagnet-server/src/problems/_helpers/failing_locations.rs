//! Checking-in location targets, each with its newest observations, and those whose state is a failure.

use chrono::TimeDelta;

use crate::health::constants::LOCATION_SILENCE_SECONDS;
use crate::location_health::main::recent_health::recent_health;
use crate::location_health::types::HealthFact;
use crate::problems::models::{FailingLocation, LiveRow, LiveTarget};
use crate::problems::types::{LiveFailures, ProblemHost};
use crate::snapshots::main::read_current_record::read_current_record;
use dagnet_store::store::errors::ControlError;
use dagnet_store::store::main::decode_row::decode_row;
use dagnet_store::store::main::query::query;
use dagnet_store::store::models::{ControlTransaction, Parameter};

/// Every live location target whose state is a failure, with the report that decided it and the snapshot it serves, and every live target's observations.
pub(crate) async fn failing_locations<H: ProblemHost>(
    transaction: ControlTransaction,
) -> Result<(ControlTransaction, LiveFailures<H>), ControlError> {
    let now = transaction.now;
    let (mut transaction, rows) = query(
        transaction,
        "SELECT DISTINCT i.location_id, l.name AS location_name, i.target \
         FROM {prefix}location_instances i JOIN {prefix}locations l ON l.location_id=i.location_id \
         WHERE l.archived_at IS NULL AND i.last_seen_at>=$1 ORDER BY l.name, i.target",
        vec![Parameter::Time(
            now - TimeDelta::seconds(LOCATION_SILENCE_SECONDS),
        )],
    )
    .await?;
    let mut failing: Vec<FailingLocation<H::State>> = Vec::new();
    let mut live: Vec<LiveTarget<H::Report>> = Vec::new();
    for row in rows {
        let LiveRow {
            location_id,
            location_name,
            target,
        } = decode_row(row)?;
        let mut observations;
        (transaction, observations) =
            recent_health::<H::Report>(transaction, location_id, Some(&target)).await?;
        let derived;
        (transaction, derived) =
            H::derived_observations(transaction, (location_id, &target)).await?;
        observations.extend(derived);
        observations.sort_by_key(|observation| std::cmp::Reverse(observation.received_at));
        let state = H::state(&observations, (&target, now));
        if let Some((failed_at, error)) = H::failure(&observations, state) {
            let serving;
            (transaction, serving) =
                read_current_record(transaction, (location_id, &target)).await?;
            failing.push(FailingLocation {
                location_id,
                location_name: location_name.clone(),
                target: target.clone(),
                state,
                failed_at,
                error,
                tier: H::fact_of(state, serving.is_some()).problem_tier(),
                serving,
            });
        }
        live.push(LiveTarget {
            location_id,
            location_name,
            target,
            observations,
        });
    }
    Ok((transaction, (failing, live)))
}
