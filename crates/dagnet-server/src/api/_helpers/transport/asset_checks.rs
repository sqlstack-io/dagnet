//! `dgn server`'s reads of its asset checks' results for a signed-in person.
use crate::api::main::transport::cached_json::cached_json;
use crate::api::main::transport::not_found::not_found;
use crate::api::models::{CheckResultPath, DefaultRole, ReadQuery, RunCheckResultPath};
use crate::api::types::{PersonAction, PersonApiHost};
use crate::node_states::main::list_person_checks::list_person_checks;
use crate::node_states::main::read_person_check::read_person_check;
use crate::node_states::models::NodeStateCache;
use crate::scheduler::models::DecidedNode;
use axum::http::HeaderMap;
use axum::response::Response;
use axum::{
    Extension, Json,
    extract::{Path, Query, State},
};
use dagnet_api::api::errors::ApiError;
use dagnet_auth::access::types::AmbientGrant;
use dagnet_auth::credentials::models::{AuditContext, AuthenticatedPerson};
use dagnet_store::store::models::ControlStore;
use uuid::Uuid;

#[utoipa::path(get, path = "/api/control/locations/{location_id}/targets/{target}/checks", operation_id = "listPersonChecks",
    params(("location_id" = Uuid, Path), ("target" = String, Path),
        ("If-None-Match" = Option<String>, Header, description = "An ETag from an earlier response; 304 while every check's newest result is unchanged")),
    responses((status = 200, body = Vec<DecidedNode>, description = "The newest success or failure of every check",
            headers(("ETag" = String, description = "\"<snapshot_id>:<digest of the body>\", or \"<digest>\" before the first publication"))),
        (status = 304, description = "Unchanged since the If-None-Match ETag", headers(("ETag" = String))),
        (status = 401, description = "Session rejected"),
        (status = 403, body = dagnet_api::api::models::ApiErrorBody)), security(("session" = []), ("cliSession" = [])))]
pub(crate) async fn checks<A: PersonAction, H: PersonApiHost>(
    (Extension(cache), Extension(context)): (Extension<NodeStateCache<H>>, Extension<AuditContext>),
    Extension(default_role): Extension<DefaultRole>,
    (Path((location_id, target)), headers): (Path<(Uuid, String)>, HeaderMap),
    Extension(AuthenticatedPerson(principal, _)): Extension<AuthenticatedPerson>,
) -> Result<Response, ApiError>
where
    DefaultRole: AmbientGrant<A>,
{
    let listing = list_person_checks::<A, H>(
        &cache,
        (&context, principal),
        (location_id, &target),
        default_role,
    )
    .await?;
    cached_json(listing, &headers)
}

#[utoipa::path(get, path = "/api/control/locations/{location_id}/targets/{target}/checks/{binding_key}", operation_id = "readPersonCheckHistory",
    params(("location_id" = Uuid, Path), ("target" = String, Path), ("binding_key" = String, Path),
        ("limit" = Option<u32>, Query, description = "Maximum results, newest first; defaults to 50, capped at 1000")),
    responses((status = 200, body = Vec<DecidedNode>, description = "Empty for an unknown check"),
        (status = 401, description = "Session rejected"),
        (status = 403, body = dagnet_api::api::models::ApiErrorBody)), security(("session" = []), ("cliSession" = [])))]
pub(crate) async fn check_history<A: PersonAction, H: PersonApiHost>(
    (State(store), Extension(context)): (State<ControlStore>, Extension<AuditContext>),
    Extension(default_role): Extension<DefaultRole>,
    (Path((location_id, target, binding_key)), Query(options)): (
        Path<(Uuid, String, String)>,
        Query<ReadQuery>,
    ),
    Extension(AuthenticatedPerson(principal, _)): Extension<AuthenticatedPerson>,
) -> Result<Json<Vec<H::CheckResult>>, ApiError>
where
    DefaultRole: AmbientGrant<A>,
{
    Ok(Json(
        read_person_check::<A, H>(
            &store,
            (&context, principal),
            (location_id, &target, &binding_key),
            (options.limit.unwrap_or(50), default_role),
        )
        .await?,
    ))
}

#[utoipa::path(get, path = "/api/control/locations/{location_id}/targets/{target}/checks/{binding_key}/results/{event_id}/evidence", operation_id = "readPersonCheckEvidence",
    params(("location_id" = Uuid, Path), ("target" = String, Path), ("binding_key" = String, Path), ("event_id" = Uuid, Path)),
    responses((status = 200, body = Option<serde_json::Value>, description = "Null: asset checks keep no rows"), (status = 401, description = "Session rejected"),
        (status = 403, body = dagnet_api::api::models::ApiErrorBody)), security(("session" = []), ("cliSession" = [])))]
pub(crate) async fn check_evidence<H: PersonApiHost>(
    (State(store), Extension(context)): (State<ControlStore>, Extension<AuditContext>),
    Path(path): Path<CheckResultPath>,
    Extension(AuthenticatedPerson(principal, _)): Extension<AuthenticatedPerson>,
) -> Result<Json<Option<H::Evidence>>, ApiError> {
    Ok(Json(
        H::check_evidence(
            &store,
            (&context, principal),
            (path.location_id, &path.target, &path.binding_key),
            path.event_id,
        )
        .await?,
    ))
}

#[utoipa::path(get, path = "/api/control/locations/{location_id}/targets/{target}/runs/{run_id}/checks/{result_id}/evidence", operation_id = "readPersonRunCheckEvidence",
    params(("location_id" = Uuid, Path), ("target" = String, Path), ("run_id" = Uuid, Path),
        ("result_id" = String, Path, description = "One check result of this run")),
    responses((status = 200, body = serde_json::Value, description = "The rows the run kept of the check's result"),
        (status = 401, description = "Session rejected"),
        (status = 403, body = dagnet_api::api::models::ApiErrorBody),
        (status = 404, description = "Run or check result not found; asset checks keep no rows")),
    security(("session" = []), ("cliSession" = [])))]
pub(crate) async fn run_check_evidence<H: PersonApiHost>(
    (State(store), Extension(context)): (State<ControlStore>, Extension<AuditContext>),
    Extension(default_role): Extension<DefaultRole>,
    Path(path): Path<RunCheckResultPath>,
    Extension(AuthenticatedPerson(principal, _)): Extension<AuthenticatedPerson>,
) -> Result<Json<H::Evidence>, ApiError> {
    H::run_check_evidence(
        &store,
        (&context, principal),
        (
            (path.location_id, &path.target, path.run_id),
            &path.result_id,
        ),
        default_role,
    )
    .await?
    .map(Json)
    .ok_or_else(|| not_found("check result not found"))
}
