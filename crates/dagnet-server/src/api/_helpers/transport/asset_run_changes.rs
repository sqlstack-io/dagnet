//! `dgn server`'s run changes for a signed-in person: cancel and rerun an asset run, and retry or cancel a member of a group run.
use crate::runs::main::requests::{
    cancel_member_in::cancel_member_in, cancel_person_run::cancel_person_run,
    member_retry_in::member_retry_in,
};
use crate::runs::models::{
    CancelMemberRequest, CancelRunRequest, RerunRequest, RetryMemberRequest,
};
use crate::runs::types::RunHost;
use crate::scheduler::main::rerun_person_run::rerun_person_run;
use crate::scheduler::main::{
    confirm_asset_retry::confirm_asset_retry, preview_asset_retry::preview_asset_retry,
};
use crate::scheduler::models::{ConfirmRetry, RetryPlan};
use axum::{Extension, Json, extract::State};
use dagnet_api::api::errors::ApiError;
use dagnet_api::api::models::MutationResponse;
use dagnet_auth::credentials::models::{AuditContext, AuthenticatedPerson};
use dagnet_store::store::main::{commit::commit, write::write};
use dagnet_store::store::models::ControlStore;

type Person = (State<ControlStore>, Extension<AuditContext>);

#[utoipa::path(post, path = "/api/control/runs/retry-member/plan", operation_id = "planAssetRetry",
    params(("x-csrf" = String, Header)), request_body = RetryMemberRequest,
    responses((status = 200, body = Option<RetryPlan>, description = "The retry on the current version, or null to keep its checkout"),
        (status = 400, body = dagnet_api::api::models::ApiErrorBody), (status = 401), (status = 403)), security(("session" = []), ("cliSession" = [])))]
pub(crate) async fn plan_retry(
    (State(store), Extension(context)): Person,
    Extension(AuthenticatedPerson(principal, _)): Extension<AuthenticatedPerson>,
    Json(request): Json<RetryMemberRequest>,
) -> Result<Json<Option<RetryPlan>>, ApiError> {
    Ok(Json(
        preview_asset_retry(&store, (&context, principal), &request).await?,
    ))
}

#[utoipa::path(post, path = "/api/control/runs/retry-member/confirm", operation_id = "confirmAssetRetry",
    params(("x-csrf" = String, Header)), request_body = ConfirmRetry,
    responses((status = 200, body = MutationResponse, description = "Whether the retry was new"),
        (status = 400, body = dagnet_api::api::models::ApiErrorBody), (status = 401), (status = 403)), security(("session" = []), ("cliSession" = [])))]
pub(crate) async fn confirm_retry(
    (State(store), Extension(context)): Person,
    Extension(AuthenticatedPerson(principal, _)): Extension<AuthenticatedPerson>,
    Json(request): Json<ConfirmRetry>,
) -> Result<Json<MutationResponse>, ApiError> {
    Ok(Json(MutationResponse {
        applied: confirm_asset_retry(&store, (&context, principal), &request).await?,
    }))
}

#[utoipa::path(post, path = "/api/control/runs/cancel", operation_id = "cancelPersonRun",
    params(("x-csrf" = String, Header)), request_body = CancelRunRequest,
    responses((status = 200, body = MutationResponse, description = "Whether the cancel was new; replaying the same request returns false"),
        (status = 400, body = dagnet_api::api::models::ApiErrorBody, description = "The run doesn't exist or already ended, the reason is empty, or a forced cancel of a run not being cancelled"),
        (status = 401, description = "Session rejected"),
        (status = 403, body = dagnet_api::api::models::ApiErrorBody)), security(("session" = []), ("cliSession" = [])))]
pub(crate) async fn cancel_run<H: RunHost>(
    (State(store), Extension(context)): Person,
    Extension(AuthenticatedPerson(principal, _)): Extension<AuthenticatedPerson>,
    Json(request): Json<CancelRunRequest>,
) -> Result<Json<MutationResponse>, ApiError> {
    Ok(Json(MutationResponse {
        applied: cancel_person_run::<H>(&store, (&context, principal), &request).await?,
    }))
}

#[utoipa::path(post, path = "/api/control/runs/rerun", operation_id = "rerunPersonRun",
    params(("x-csrf" = String, Header)), request_body = RerunRequest,
    responses((status = 200, body = MutationResponse, description = "Whether the rerun was new; replaying the same request returns false"),
        (status = 400, body = dagnet_api::api::models::ApiErrorBody, description = "The source run wasn't found or hasn't ended, the nodes aren't in its selection, or it has no unfinished nodes to rerun from failure"),
        (status = 401, description = "Session rejected"),
        (status = 403, body = dagnet_api::api::models::ApiErrorBody)), security(("session" = []), ("cliSession" = [])))]
pub(crate) async fn rerun(
    (State(store), Extension(context)): Person,
    Extension(AuthenticatedPerson(principal, _)): Extension<AuthenticatedPerson>,
    Json(request): Json<RerunRequest>,
) -> Result<Json<MutationResponse>, ApiError> {
    Ok(Json(MutationResponse {
        applied: rerun_person_run(&store, (&context, principal), &request).await?,
    }))
}

#[utoipa::path(post, path = "/api/control/runs/retry-member", operation_id = "retryGroupMember",
    params(("x-csrf" = String, Header)), request_body = RetryMemberRequest,
    responses((status = 200, body = MutationResponse, description = "Whether the member's next attempt was new; replaying the same request returns false"),
        (status = 400, body = dagnet_api::api::models::ApiErrorBody, description = "The group run has ended, the job hasn't started, is being cancelled or isn't a member, or it has no unfinished nodes"),
        (status = 401, description = "Session rejected"),
        (status = 403, body = dagnet_api::api::models::ApiErrorBody)), security(("session" = []), ("cliSession" = [])))]
pub(crate) async fn retry_member<H: RunHost>(
    (State(store), Extension(context)): Person,
    Extension(AuthenticatedPerson(principal, _)): Extension<AuthenticatedPerson>,
    Json(request): Json<RetryMemberRequest>,
) -> Result<Json<MutationResponse>, ApiError> {
    let (transaction, applied) =
        member_retry_in::<H>(&store, (&context, principal), &request).await?;
    commit(transaction).await?;
    Ok(Json(MutationResponse { applied }))
}

#[utoipa::path(post, path = "/api/control/runs/cancel-member", operation_id = "cancelGroupMember",
    params(("x-csrf" = String, Header)), request_body = CancelMemberRequest,
    responses((status = 200, body = MutationResponse, description = "Whether the cancel was new; replaying the same request returns false"),
        (status = 400, body = dagnet_api::api::models::ApiErrorBody, description = "The group run wasn't found, the job isn't a member, the member already ended, or the reason is empty"),
        (status = 401, description = "Session rejected"),
        (status = 403, body = dagnet_api::api::models::ApiErrorBody)), security(("session" = []), ("cliSession" = [])))]
pub(crate) async fn cancel_member<H: RunHost>(
    (State(store), Extension(context)): Person,
    Extension(AuthenticatedPerson(principal, _)): Extension<AuthenticatedPerson>,
    Json(request): Json<CancelMemberRequest>,
) -> Result<Json<MutationResponse>, ApiError> {
    let applied = write(&store, |transaction| {
        cancel_member_in::<H>(transaction, (&context, principal), &request)
    })
    .await?;
    Ok(Json(MutationResponse { applied }))
}
