//! A person asks `dgn server` what a published asset job would build now, on the newest generation of its snapshot, without queuing it.

use uuid::Uuid;

use crate::api::models::DefaultRole;
use crate::scheduler::_helpers::asset::manual::{
    authorize_launch, authorized_job, validate_launch,
};
use crate::scheduler::_helpers::asset::named::{generation_of, waiting_twin};
use crate::scheduler::models::{AssetJobRunRequest, JobPlanResponse};
use dagnet_auth::credentials::models::AuditContext;
use dagnet_store::store::errors::ControlError;
use dagnet_store::store::main::write::write;
use dagnet_store::store::models::ControlStore;

/// The plan of `request` for the signed-in person: the snapshot and generation it would start on, what it would build, and the waiting run it would join.
pub async fn plan_person_job_run(
    store: &ControlStore,
    (context, principal): (&AuditContext, Uuid),
    (request, default_role, allow_named_snapshots): (&AssetJobRunRequest, DefaultRole, bool),
) -> Result<JobPlanResponse, ControlError> {
    validate_launch(request, allow_named_snapshots)?;
    write(store, |transaction| async move {
        let (transaction, context) =
            authorize_launch(transaction, (context, principal), (request, default_role)).await?;
        let (transaction, (_, ((snapshot_id, _), _, selection))) =
            authorized_job(transaction, (&context, principal), (request, default_role)).await?;
        let (transaction, generation) = generation_of(transaction, snapshot_id).await?;
        let (transaction, joins) = waiting_twin(transaction, request).await?;
        Ok((
            transaction,
            JobPlanResponse {
                snapshot_id,
                generation,
                selection: selection.into_iter().collect(),
                joins,
            },
        ))
    })
    .await
}
