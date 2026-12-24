//! `dgn server`'s reads of its published jobs, triggers and snapshots for a signed-in person; refusal precedes every lookup.
use crate::access::main::list_role_definitions::list_role_definitions;
use crate::access::models::Action;
use crate::access::models::{RoleOverview, RoleOverviewGrant};
use crate::api::models::{DefaultRole, ReadQuery};
use crate::declarations::main::list_person_jobs::list_person_jobs;
use crate::declarations::main::read_person_providers::read_person_providers;
use crate::declarations::models::{JobRecord, ProvidersRead, ServerPoolCaps};
use crate::scheduler::models::AssetRunHost;
use crate::snapshots::main::list_person_snapshots::list_person_snapshots;
use crate::snapshots::models::PublishedSnapshot;
use axum::{
    Extension, Json,
    extract::{Path, Query, State},
};
use dagnet_api::api::errors::ApiError;
use dagnet_auth::credentials::models::{AuditContext, AuthenticatedPerson};
use dagnet_store::store::models::ControlStore;
use serde_json::Value;
use uuid::Uuid;

type Person = (State<ControlStore>, Extension<AuditContext>);

#[utoipa::path(get, path = "/api/control/locations/{location_id}/targets/{target}/jobs", operation_id = "listPersonJobs",
    params(("location_id" = Uuid, Path), ("target" = String, Path)),
    responses((status = 200, body = [JobRecord<Value>]), (status = 401, description = "Session rejected"),
        (status = 403, body = dagnet_api::api::models::ApiErrorBody)), security(("session" = []), ("cliSession" = [])))]
pub(crate) async fn jobs(
    (State(store), Extension(context)): Person,
    (Extension(default_role), Extension(caps)): (Extension<DefaultRole>, Extension<ServerPoolCaps>),
    Path((location_id, target)): Path<(Uuid, String)>,
    Extension(AuthenticatedPerson(principal, _)): Extension<AuthenticatedPerson>,
) -> Result<Json<Vec<JobRecord<Value>>>, ApiError> {
    Ok(Json(
        list_person_jobs::<Action, AssetRunHost>(
            &store,
            (&context, principal),
            (location_id, &target),
            (default_role, &caps),
        )
        .await?,
    ))
}

#[utoipa::path(get, path = "/api/admin/locations/{location_id}/targets/{target}/roles", operation_id = "listRoleDefinitions",
    params(("location_id" = Uuid, Path), ("target" = String, Path)),
    responses((status = 200, body = [RoleOverview<RoleOverviewGrant<Action>>], description = "Built-in roles, then the target's published custom roles"),
        (status = 401, description = "Session rejected"),
        (status = 403, body = dagnet_api::api::models::ApiErrorBody)), security(("session" = []), ("cliSession" = [])))]
pub(crate) async fn roles(
    (State(store), Extension(context)): Person,
    Path((location_id, target)): Path<(Uuid, String)>,
    Extension(AuthenticatedPerson(principal, _)): Extension<AuthenticatedPerson>,
) -> Result<Json<Vec<RoleOverview<RoleOverviewGrant<Action>>>>, ApiError> {
    Ok(Json(
        list_role_definitions::<Action>(&store, (&context, principal), (location_id, &target))
            .await?,
    ))
}

#[utoipa::path(get, path = "/api/control/locations/{location_id}/targets/{target}/providers", operation_id = "readPersonProviders",
    params(("location_id" = Uuid, Path), ("target" = String, Path)),
    responses((status = 200, body = ProvidersRead, description = "Declared providers without setting values"), (status = 401, description = "Session rejected"),
        (status = 403, body = dagnet_api::api::models::ApiErrorBody)), security(("session" = []), ("cliSession" = [])))]
pub(crate) async fn providers(
    (State(store), Extension(context)): Person,
    Extension(default_role): Extension<DefaultRole>,
    Path((location_id, target)): Path<(Uuid, String)>,
    Extension(AuthenticatedPerson(principal, _)): Extension<AuthenticatedPerson>,
) -> Result<Json<ProvidersRead>, ApiError> {
    Ok(Json(
        read_person_providers::<Action, AssetRunHost>(
            &store,
            (&context, principal),
            (location_id, &target),
            default_role,
        )
        .await?,
    ))
}

#[utoipa::path(get, path = "/api/control/locations/{location_id}/targets/{target}/snapshots", operation_id = "listPersonSnapshots",
    params(("location_id" = Uuid, Path), ("target" = String, Path),
        ("limit" = Option<u32>, Query, description = "Maximum recent publications; defaults to 20, capped at 100")),
    responses((status = 200, body = [PublishedSnapshot<Value>], description = "Publications newest first, each with its changed nodes and roles"),
        (status = 401, description = "Session rejected"),
        (status = 403, body = dagnet_api::api::models::ApiErrorBody)), security(("session" = []), ("cliSession" = [])))]
pub(crate) async fn snapshots(
    (State(store), Extension(context)): Person,
    Extension(default_role): Extension<DefaultRole>,
    (Path((location_id, target)), Query(options)): (Path<(Uuid, String)>, Query<ReadQuery>),
    Extension(AuthenticatedPerson(principal, _)): Extension<AuthenticatedPerson>,
) -> Result<Json<Vec<PublishedSnapshot<Value>>>, ApiError> {
    Ok(Json(
        list_person_snapshots::<Action, AssetRunHost>(
            &store,
            (&context, principal),
            ((location_id, &target), options.limit.unwrap_or(20)),
            default_role,
        )
        .await?,
    ))
}
