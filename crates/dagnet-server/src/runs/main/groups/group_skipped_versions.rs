//! `group_skipped_versions`: the skipped versions of each of the group runs `groups`, by generation, each distinct skip once; a run whose members skipped none is absent.

use crate::runs::_helpers::groups::versions::skipped_versions_of;
use crate::runs::models::SkippedVersion;
use crate::runs::types::RunHost;
use dagnet_store::store::errors::ControlError;
use dagnet_store::store::models::ControlTransaction;
use std::collections::BTreeMap;
use uuid::Uuid;

/// The skipped versions of each of the group runs `groups`, by generation, each distinct skip once; a run whose members skipped none is absent.
pub(crate) async fn group_skipped_versions<H: RunHost>(
    transaction: ControlTransaction,
    groups: &[Uuid],
) -> Result<(ControlTransaction, BTreeMap<Uuid, Vec<SkippedVersion>>), ControlError> {
    skipped_versions_of::<H>(transaction, groups).await
}
