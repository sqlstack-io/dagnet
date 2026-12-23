//! `held_takeovers`: the takeovers of the nodes `request`'s run holds when its claim is read: those it writes and isn't waiting for.

use crate::lost_runs::models::StaleClaimTimeout;
use crate::runs::_helpers::lifecycle::takeovers::takeovers;
use crate::runs::models::Takeover;
use crate::runs::types::RunChangeKind;
use crate::runs::types::RunRequestFields;
use dagnet_store::store::errors::ControlError;
use dagnet_store::store::models::ControlTransaction;
use std::collections::BTreeSet;

/// The takeovers of the nodes `request`'s run holds when its claim is read: those it writes and isn't waiting for.
pub(crate) async fn held_takeovers<C: RunChangeKind>(
    transaction: ControlTransaction,
    (request, limit): (&impl RunRequestFields, StaleClaimTimeout),
    waiting: &BTreeSet<String>,
) -> Result<(ControlTransaction, Vec<Takeover>), ControlError> {
    let held: BTreeSet<String> = request.write_set().difference(waiting).cloned().collect();
    takeovers::<C>(
        transaction,
        (request.run_id(), request.target(), limit),
        &held,
    )
    .await
}
