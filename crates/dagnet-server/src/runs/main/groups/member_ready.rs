//! Whether a queued group member may start now, for a host that claims its runs itself.

use std::collections::BTreeMap;

use uuid::Uuid;

use crate::runs::_helpers::groups::selection::child_ready;
use crate::runs::models::JobGroupContext;
use crate::runs::types::RunHost;
use dagnet_store::store::errors::ControlError;
use dagnet_store::store::models::ControlTransaction;

/// Whether `request` may start: a run outside a group always may, and a member once its group run started and the members it waits for ended. `groups` caches each group read for the rest of one claim scan.
pub async fn member_ready<H: RunHost>(
    transaction: ControlTransaction,
    request: &H::Request,
    groups: BTreeMap<Uuid, JobGroupContext<H>>,
) -> Result<
    (
        ControlTransaction,
        (BTreeMap<Uuid, JobGroupContext<H>>, bool),
    ),
    ControlError,
> {
    child_ready::<H>(transaction, request, groups, None).await
}
