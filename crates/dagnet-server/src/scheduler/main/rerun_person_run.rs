//! A person reruns an ended asset run on `dgn server`: whole, of named nodes, or from failure, as a new run of the same job and snapshot.

use uuid::Uuid;

use crate::access::models::Action;
use crate::runs::main::history::request_rerun::request_rerun;
use crate::runs::models::RerunRequest;
use crate::scheduler::_helpers::asset::changes::{authorize_asset_run, freeze_rerun};
use crate::scheduler::models::AssetRun;
use dagnet_auth::credentials::models::AuditContext;
use dagnet_store::store::errors::ControlError;
use dagnet_store::store::main::write::write;
use dagnet_store::store::models::ControlStore;

/// Queue `request`'s rerun for the signed-in person; not applied when the same run ID already queued the same rerun.
pub async fn rerun_person_run(
    store: &ControlStore,
    (context, principal): (&AuditContext, Uuid),
    request: &RerunRequest,
) -> Result<bool, ControlError> {
    write(store, |transaction| {
        request_rerun::<AssetRun>(
            transaction,
            (context, Some(principal)),
            request,
            (
                async |transaction, credentials, frozen: &AssetRun| {
                    authorize_asset_run(transaction, credentials, (frozen, Action::RunRerun)).await
                },
                async |transaction, credentials, rerun| {
                    freeze_rerun(transaction, credentials, rerun).await
                },
                async |transaction, frozen: &AssetRun| frozen.enqueue(transaction).await,
            ),
        )
    })
    .await
}
