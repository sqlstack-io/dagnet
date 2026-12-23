//! A person queues a published asset job on `dgn server` now, narrowed by selectors the server resolves over the job's snapshot.

use serde_json::json;
use uuid::Uuid;

use crate::access::main::authorize_listing::authorize_listing;
use crate::access::models::Action;
use crate::api::models::DefaultRole;
use crate::runs::main::history::{
    record_authored::record_authored, refuse_derived_run_id::refuse_derived_run_id,
    request_retry::request_retry,
};
use crate::scheduler::_helpers::asset::manual::{
    current_job, narrowed_selection, refuse_unknown_job,
};
use crate::scheduler::constants::MANUAL_JOB_AUDIT_TAG;
use crate::scheduler::models::{AssetJobRunRequest, AssetRun};
use dagnet_auth::access::main::decisions::authorize_person::authorize_person;
use dagnet_auth::access::models::PermissionScope;
use dagnet_auth::credentials::main::audit::append_audit::append_audit;
use dagnet_auth::credentials::models::AuditContext;
use dagnet_store::store::errors::ControlError;
use dagnet_store::store::main::write::write;
use dagnet_store::store::models::{ControlStore, ControlTransaction};

/// Queue `request` for the signed-in person; false when the same run ID already queued the same request.
pub async fn request_person_job_run(
    store: &ControlStore,
    credentials: (&AuditContext, Uuid),
    (request, default_role): (&AssetJobRunRequest, DefaultRole),
) -> Result<bool, ControlError> {
    refuse_derived_run_id(request.run_id)?;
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
) -> Result<(ControlTransaction, bool), ControlError> {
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
        return Ok((transaction, false));
    }
    let (transaction, published) = current_job(transaction, request).await?;
    let Some((snapshot_id, job)) = published else {
        return refuse_unknown_job(transaction, (&context, principal), (request, default_role))
            .await;
    };
    let (transaction, selection) = if narrowed {
        narrowed_selection(transaction, (snapshot_id, &job), request).await?
    } else {
        (transaction, job.selection.clone())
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
    let run = AssetRun {
        run_id: request.run_id,
        location_id: request.location_id,
        target: request.target.clone(),
        snapshot_id,
        job_key: request.job_key.clone(),
        trigger_id: None,
        tick_id: None,
        requested_by: Some(context.actor.clone()),
        priority: request.priority,
        write_set: selection
            .iter()
            .filter(|key| key.starts_with("asset:"))
            .cloned()
            .collect(),
        selection,
        settings: job.settings,
        pools: job.pools,
    };
    let transaction = run.enqueue(transaction).await?;
    let transaction = record_authored(transaction, &context, (request.run_id, &authored)).await?;
    let transaction = append_audit(
        transaction,
        &context,
        (
            Uuid::new_v5(&request.run_id, MANUAL_JOB_AUDIT_TAG),
            "job.run_requested",
        ),
        (
            json!({"location_id":request.location_id,"target":request.target,"job_key":request.job_key,"run_id":request.run_id}),
            json!(null),
            json!({"request":request,"selection":run.selection}),
        ),
    )
    .await?;
    Ok((transaction, true))
}
