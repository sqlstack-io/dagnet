//! A person queues a published asset job on `dgn server` now, narrowed by selectors the server resolves over the job's snapshot.

use serde_json::json;
use uuid::Uuid;

use crate::access::main::authorize_listing::authorize_listing;
use crate::access::models::Action;
use crate::api::models::DefaultRole;
use crate::runs::main::history::{
    refuse_derived_run_id::refuse_derived_run_id, request_retry::request_retry,
};
use crate::scheduler::_helpers::asset::manual::{queue_own, refuse_unknown_job, requested_job};
use crate::scheduler::_helpers::asset::named::{join_waiting, waiting_twin};
use crate::scheduler::models::{AssetJobRunRequest, JobRunResponse};
use dagnet_auth::access::main::decisions::authorize_person::authorize_person;
use dagnet_auth::access::models::PermissionScope;
use dagnet_auth::credentials::models::AuditContext;
use dagnet_store::snapshots::models::Target;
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
    if let Some(name) = &request.snapshot {
        Target {
            location_id: request.location_id,
            target: request.target.clone(),
            allow_named_snapshots,
        }
        .key(name)?;
    }
    if request.target.trim().is_empty()
        || request.job_key.trim().is_empty()
        || request.reason.trim().is_empty()
    {
        return Err(ControlError::Invalid(
            "a job run needs a target, job and reason".into(),
        ));
    }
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
    let target = (request.location_id, request.target.as_str());
    let (mut transaction, context) = authorize_person(
        transaction,
        (context, principal),
        &PermissionScope::action(Action::JobRun, Some(target)),
        default_role,
    )
    .await?;
    let narrowed = !request.select.is_empty() || !request.exclude.is_empty();
    if narrowed {
        (transaction, _) =
            authorize_listing::<Action>(transaction, (&context, principal), target, default_role)
                .await?;
    }
    let authored = json!(request);
    let retry;
    (transaction, retry) =
        request_retry(transaction, &context, (request.run_id, &authored)).await?;
    if retry {
        return Ok((transaction, own(false)));
    }
    let (transaction, published) = requested_job(transaction, request, narrowed).await?;
    let Some((snapshot_id, job, selection)) = published else {
        return refuse_unknown_job(transaction, (&context, principal), (request, default_role))
            .await;
    };
    let (transaction, context) = authorize_person(
        transaction,
        (&context, principal),
        &PermissionScope {
            nodes: selection.clone(),
            ..PermissionScope::action(Action::JobRun, Some(target))
        },
        default_role,
    )
    .await?;
    let (transaction, twin) = waiting_twin(transaction, request).await?;
    if let Some(run_id) = twin {
        return join_waiting(transaction, &context, (request, run_id)).await;
    }
    let job = (snapshot_id, job, selection);
    let transaction = queue_own(transaction, &context, (request, job), &authored).await?;
    Ok((transaction, own(true)))
}
