//! A person asks `dgn server` what a published asset job would build now, on the newest generation of its snapshot, without queuing it.

use uuid::Uuid;

use crate::api::models::DefaultRole;
use crate::scheduler::_helpers::asset::manual::{
    authorize_launch, authorized_job, job_conflicts, validate_launch,
};
use crate::scheduler::_helpers::asset::named::{generation_of, waiting_twin};
use crate::scheduler::_helpers::asset::preview::preview;
use crate::scheduler::models::{AssetJobRunRequest, JobPlanResponse};
use dagnet_auth::credentials::models::AuditContext;
use dagnet_control::inventory::main::{
    capacity::capacity, reason::reason, unplaceable::unplaceable,
};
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
        let (transaction, (_, job)) =
            authorized_job(transaction, (&context, principal), (request, default_role)).await?;
        let (transaction, generation) = generation_of(transaction, job.snapshot_id).await?;
        let (transaction, (inputs, reuse)) =
            preview(transaction, (request, &job), (principal, default_role)).await?;
        let (transaction, unplaceable_reasons) = if job.resources.is_empty() {
            (transaction, Default::default())
        } else {
            let (transaction, readings) =
                capacity(transaction, (request.location_id, &request.target)).await?;
            let (transaction, mut reasons) = job_conflicts(
                transaction,
                (job.snapshot_id, job.kind, &request.job_key),
                &job.resources,
                &readings,
            )
            .await?;
            for key in unplaceable(&job.resources, &readings) {
                let explanation = reason(&job.resources[&key]);
                reasons.insert(key, explanation.to_owned());
            }
            (transaction, reasons)
        };
        let (transaction, joins) = if unplaceable_reasons.is_empty() {
            waiting_twin(transaction, request).await?
        } else {
            (transaction, None)
        };
        Ok((
            transaction,
            JobPlanResponse {
                inputs,
                reuse,
                snapshot_id: job.snapshot_id,
                generation,
                selection: job.selection.into_iter().collect(),
                unplaceable: unplaceable_reasons.keys().cloned().collect(),
                unplaceable_reasons,
                resources: job.resources,
                resource_overrides: job.changes,
                joins,
            },
        ))
    })
    .await
}
