//! A person queues a published asset job on `dgn server` now, narrowed by selectors the server resolves over the job's snapshot.

use serde_json::json;
use uuid::Uuid;

use crate::api::models::DefaultRole;
use crate::runs::main::history::{
    refuse_derived_run_id::refuse_derived_run_id, request_retry::request_retry,
};
use crate::scheduler::_helpers::asset::manual::{
    authorize_launch, authorized_job, queue_own, unsupported, validate_launch,
};
use crate::scheduler::_helpers::asset::named::{join_waiting, waiting_twin};
use crate::scheduler::models::{AssetJobRunRequest, JobRunResponse};
use dagnet_auth::credentials::models::AuditContext;
use dagnet_store::store::errors::ControlError;
use dagnet_store::store::main::write::write;
use dagnet_store::store::models::{ControlStore, ControlTransaction};

/// Queue `request` for the signed-in person, or join the run still waiting on the same named snapshot that it asks for again; not applied when the same run ID already queued the same request.
pub async fn request_person_job_run(
    store: &ControlStore,
    credentials: (&AuditContext, Uuid),
    (request, default_role, allow_named_snapshots): (&AssetJobRunRequest, DefaultRole, bool),
) -> Result<JobRunResponse, ControlError> {
    refuse_derived_run_id(request.run_id)?;
    validate_launch(request, allow_named_snapshots)?;
    write(store, |transaction| {
        queue(transaction, credentials, (request, default_role))
    })
    .await
}

async fn queue(
    transaction: ControlTransaction,
    (context, principal): (&AuditContext, Uuid),
    (request, default_role): (&AssetJobRunRequest, DefaultRole),
) -> Result<(ControlTransaction, JobRunResponse), ControlError> {
    let own = |applied| JobRunResponse {
        applied,
        run_id: request.run_id,
    };
    let (transaction, context) =
        authorize_launch(transaction, (context, principal), (request, default_role)).await?;
    let authored = json!(request);
    let (transaction, retry) =
        request_retry(transaction, &context, (request.run_id, &authored)).await?;
    if retry {
        return Ok((transaction, own(false)));
    }
    let (transaction, (context, job)) =
        authorized_job(transaction, (&context, principal), (request, default_role)).await?;
    let (transaction, missing) = unsupported(
        transaction,
        (request.location_id, &request.target),
        (job.snapshot_id, job.kind, &request.job_key),
        (job.resources.clone(), !job.changes.is_empty()),
    )
    .await?;
    if let Some(key) = missing {
        return Err(ControlError::ResourcesUnsupported(key));
    }
    let (transaction, twin) = waiting_twin(transaction, request).await?;
    if let Some(run_id) = twin {
        return join_waiting(transaction, &context, (request, run_id)).await;
    }
    let transaction = queue_own(transaction, &context, (request, job), &authored).await?;
    Ok((transaction, own(true)))
}
