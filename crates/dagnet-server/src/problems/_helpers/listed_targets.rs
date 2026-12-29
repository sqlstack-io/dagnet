//! The targets a problem scan names, and those of them a person may view.

use std::collections::BTreeSet;

use uuid::Uuid;

use crate::access::main::holds_target_in::holds_target_in;
use crate::acknowledgements::types::AcknowledgementHost;
use crate::api::models::DefaultRole;
use crate::problems::models::ProblemScan;
use crate::problems::types::HostProblems;
use dagnet_auth::access::types::AmbientGrant;
use dagnet_store::store::errors::ControlError;
use dagnet_store::store::main::begin::begin;
use dagnet_store::store::main::commit::commit;
use dagnet_store::store::models::{ControlStore, TransactionMode};

/// Every target `scan` names a problem of.
pub(crate) fn named_targets<S, P, F>(scan: &ProblemScan<S, P>) -> BTreeSet<(Uuid, String)>
where
    P: HostProblems<F>,
{
    let scoped = &scan.scoped;
    let triggers = &scoped.triggers;
    scan.broken
        .iter()
        .map(|location| (location.location_id, location.target.clone()))
        .chain(
            scan.failing
                .iter()
                .map(|location| (location.location_id, location.target.clone())),
        )
        .chain(scoped.host.targets())
        .chain(
            scan.calendar_renewals
                .iter()
                .map(|calendar| (calendar.location_id, calendar.target.clone())),
        )
        .chain(scoped.late_targets.iter().cloned())
        .chain(
            scoped
                .low_calendars
                .iter()
                .map(|calendar| (calendar.location_id, calendar.target.clone())),
        )
        .chain(
            triggers
                .skipped
                .iter()
                .map(|trigger| (trigger.location_id, trigger.target.clone())),
        )
        .chain(
            triggers
                .rechecked
                .iter()
                .map(|sensor| (sensor.location_id, sensor.target.clone())),
        )
        .chain(
            triggers
                .dropped
                .iter()
                .map(|calendar| (calendar.location_id, calendar.target.clone())),
        )
        .chain(
            scoped
                .skipped_events
                .iter()
                .filter_map(|event| event.location_id.zip(event.target.clone())),
        )
        .collect()
}

/// The targets of `named` the person may view.
pub(crate) async fn listed_targets<A: AcknowledgementHost>(
    store: &ControlStore,
    named: BTreeSet<(Uuid, String)>,
    (principal_id, default_role): (Uuid, DefaultRole),
) -> Result<BTreeSet<(Uuid, String)>, ControlError>
where
    DefaultRole: AmbientGrant<A>,
{
    let mut listed: BTreeSet<(Uuid, String)> = BTreeSet::new();
    let mut transaction = begin(store, TransactionMode::Read).await?;
    for (location_id, target) in named {
        let holds;
        (transaction, holds) = holds_target_in::<A>(
            transaction,
            principal_id,
            (A::VIEW, location_id, &target),
            default_role,
        )
        .await?;
        if holds {
            listed.insert((location_id, target));
        }
    }
    commit(transaction).await?;
    Ok(listed)
}
