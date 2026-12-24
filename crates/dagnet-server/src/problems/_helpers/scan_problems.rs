//! Live problem queries over every target; callers decide who may see each target's.

use chrono::TimeDelta;

use crate::acknowledgements::types::AcknowledgementHost;
use crate::events::main::recent_servers::recent_servers;
use crate::health::constants::LOCATION_SILENCE_SECONDS;
use crate::location_health::models::ProblemFact;
use crate::location_health::types::HealthFact;
use crate::problems::_helpers::failing_locations::failing_locations;
use crate::problems::_helpers::location_problems::location_problems;
use crate::problems::_helpers::problem_targets::tiered;
use crate::problems::models::ProblemScan;
use crate::problems::types::ProblemHost;
use dagnet_store::store::errors::ControlError;
use dagnet_store::store::main::begin::begin;
use dagnet_store::store::main::commit::commit;
use dagnet_store::store::main::decode_row::decode_row;
use dagnet_store::store::main::query::query;
use dagnet_store::store::models::{ControlStore, Parameter, TransactionMode};

/// The scheduler lease, recent servers, silent and failing locations, and every target's other problems, in one read.
pub(crate) async fn scan_problems<A: AcknowledgementHost, H: ProblemHost>(
    store: &ControlStore,
    host: &H,
) -> Result<ProblemScan<H::State, H::Problems>, ControlError> {
    let transaction = begin(store, TransactionMode::Read).await?;
    let now = transaction.now;
    let (transaction, leases) = query(
        transaction,
        "SELECT holder, epoch, expires_at FROM {prefix}scheduler_lease WHERE name='scheduler'",
        vec![],
    )
    .await?;
    let (transaction, locations) = query(
        transaction,
        "SELECT i.location_id, l.name AS location_name, i.target, MAX(i.last_seen_at) AS last_seen_at \
         FROM {prefix}location_instances i JOIN {prefix}locations l ON l.location_id=i.location_id \
         WHERE l.archived_at IS NULL GROUP BY i.location_id,l.name,i.target \
         HAVING MAX(i.last_seen_at)<$1 ORDER BY i.location_id,i.target",
        vec![Parameter::Time(now - TimeDelta::seconds(LOCATION_SILENCE_SECONDS))],
    )
    .await?;
    let (transaction, servers) =
        recent_servers::<A::LocationState, A::RunFailure>(transaction).await?;
    let (transaction, (failing, live)) = failing_locations::<H>(transaction).await?;
    let (transaction, scoped) = location_problems::<A, H>(transaction, host, (None, &live)).await?;
    commit(transaction).await?;
    let silent = H::Fact::from(ProblemFact::NotCheckingIn).problem_tier();
    Ok(ProblemScan {
        now,
        lease: leases.into_iter().next().map(decode_row).transpose()?,
        servers,
        broken: locations
            .into_iter()
            .map(|row| decode_row(tiered(row, silent)))
            .collect::<Result<_, _>>()?,
        failing,
        scoped,
    })
}
