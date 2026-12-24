//! `dgn server`'s reads of its published jobs, triggers and snapshots for a signed-in person; refusal precedes every lookup.
use crate::access::main::list_role_definitions::list_role_definitions;
use crate::access::models::Action;
use crate::access::models::{RoleOverview, RoleOverviewGrant};
use crate::api::main::transport::not_found::not_found;
use crate::api::models::{DefaultRole, ReadQuery};
use crate::declarations::main::list_person_jobs::list_person_jobs;
use crate::declarations::main::list_person_triggers::list_person_triggers;
use crate::declarations::main::read_person_job::read_person_job;
use crate::declarations::main::read_person_providers::read_person_providers;
use crate::declarations::models::{
    JobDetailRecord, JobRecord, PersonTriggerRecord, ProvidersRead, ServerPoolCaps,
};
use crate::scheduler::models::{AssetDocument, AssetRunHost};
use crate::sensors::main::read_person_sensor::read_person_sensor;
use crate::sensors::models::{AssetSensor, PersonSensorState};
use crate::snapshots::main::list_person_snapshots::list_person_snapshots;
use crate::snapshots::models::PublishedSnapshot;
use axum::{
    Extension, Json,
    extract::{Path, Query, State},
};
use dagnet_api::api::errors::ApiError;
use dagnet_auth::credentials::models::{AuditContext, AuthenticatedPerson};
use dagnet_store::store::models::ControlStore;
use uuid::Uuid;

type Person = (State<ControlStore>, Extension<AuditContext>);

#[utoipa::path(get, path = "/api/control/locations/{location_id}/targets/{target}/jobs", operation_id = "listPersonJobs",
    params(("location_id" = Uuid, Path), ("target" = String, Path)),
    responses((status = 200, body = [JobRecord<AssetDocument>]), (status = 401, description = "Session rejected"),
        (status = 403, body = dagnet_api::api::models::ApiErrorBody)), security(("session" = []), ("cliSession" = [])))]
pub(crate) async fn jobs(
    (State(store), Extension(context)): Person,
    (Extension(default_role), Extension(caps)): (Extension<DefaultRole>, Extension<ServerPoolCaps>),
    Path((location_id, target)): Path<(Uuid, String)>,
    Extension(AuthenticatedPerson(principal, _)): Extension<AuthenticatedPerson>,
) -> Result<Json<Vec<JobRecord<AssetDocument>>>, ApiError> {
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
    responses((status = 200, body = [PublishedSnapshot<AssetDocument>], description = "Publications newest first, each with its changed nodes and roles"),
        (status = 401, description = "Session rejected"),
        (status = 403, body = dagnet_api::api::models::ApiErrorBody)), security(("session" = []), ("cliSession" = [])))]
pub(crate) async fn snapshots(
    (State(store), Extension(context)): Person,
    Extension(default_role): Extension<DefaultRole>,
    (Path((location_id, target)), Query(options)): (Path<(Uuid, String)>, Query<ReadQuery>),
    Extension(AuthenticatedPerson(principal, _)): Extension<AuthenticatedPerson>,
) -> Result<Json<Vec<PublishedSnapshot<AssetDocument>>>, ApiError> {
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

#[utoipa::path(get, path = "/api/control/locations/{location_id}/targets/{target}/triggers", operation_id = "listPersonTriggers",
    params(("location_id" = Uuid, Path), ("target" = String, Path)),
    responses((status = 200, body = [PersonTriggerRecord<AssetDocument>], description = "Published triggers with their newest tick"), (status = 401, description = "Session rejected"),
        (status = 403, body = dagnet_api::api::models::ApiErrorBody)), security(("session" = []), ("cliSession" = [])))]
pub(crate) async fn triggers(
    (State(store), Extension(context)): Person,
    Extension(default_role): Extension<DefaultRole>,
    Path((location_id, target)): Path<(Uuid, String)>,
    Extension(AuthenticatedPerson(principal, _)): Extension<AuthenticatedPerson>,
) -> Result<Json<Vec<PersonTriggerRecord<AssetDocument>>>, ApiError> {
    Ok(Json(
        list_person_triggers::<Action, AssetRunHost>(
            &store,
            (&context, principal),
            (location_id, &target),
            default_role,
        )
        .await?,
    ))
}

#[utoipa::path(get, path = "/api/control/locations/{location_id}/targets/{target}/triggers/{trigger_id}/sensor", operation_id = "readPersonSensorState",
    params(("location_id" = Uuid, Path), ("target" = String, Path), ("trigger_id" = Uuid, Path),
        ("limit" = Option<u32>, Query, description = "Maximum recent checks and run requests; defaults to 100, capped at 1000")),
    responses((status = 200, body = PersonSensorState, description = "The cursor, recent checks newest first and requested runs"),
        (status = 401, description = "Session rejected"),
        (status = 403, body = dagnet_api::api::models::ApiErrorBody),
        (status = 404, description = "Sensor not found for a person who may view the whole target")),
    security(("session" = []), ("cliSession" = [])))]
pub(crate) async fn sensor_state(
    (State(store), Extension(context)): Person,
    Extension(default_role): Extension<DefaultRole>,
    (Path((location_id, target, trigger_id)), Query(options)): (
        Path<(Uuid, String, Uuid)>,
        Query<ReadQuery>,
    ),
    Extension(AuthenticatedPerson(principal, _)): Extension<AuthenticatedPerson>,
) -> Result<Json<PersonSensorState>, ApiError> {
    read_person_sensor::<Action, AssetSensor>(
        &store,
        (&context, principal),
        (
            (location_id, &target),
            (trigger_id, options.limit.unwrap_or(100)),
        ),
        default_role,
    )
    .await?
    .map(Json)
    .ok_or_else(|| not_found("sensor not found"))
}

#[utoipa::path(get, path = "/api/control/locations/{location_id}/targets/{target}/jobs/{job_key}", operation_id = "readPersonJob",
    params(("location_id" = Uuid, Path), ("target" = String, Path), ("job_key" = String, Path)),
    responses((status = 200, body = JobDetailRecord<AssetDocument, Vec<AssetDocument>>), (status = 401, description = "Session rejected"),
        (status = 403, body = dagnet_api::api::models::ApiErrorBody, description = "Needs view on every current node of the target"),
        (status = 404, description = "No published job by that name")),
    security(("session" = []), ("cliSession" = [])))]
pub(crate) async fn job(
    (State(store), Extension(context)): Person,
    (Extension(default_role), Extension(caps)): (Extension<DefaultRole>, Extension<ServerPoolCaps>),
    Path((location_id, target, job_key)): Path<(Uuid, String, String)>,
    Extension(AuthenticatedPerson(principal, _)): Extension<AuthenticatedPerson>,
) -> Result<Json<JobDetailRecord<AssetDocument, Vec<AssetDocument>>>, ApiError> {
    read_person_job::<Action, AssetRunHost>(
        &store,
        (&context, principal),
        (location_id, &target, &job_key),
        (default_role, &caps),
    )
    .await?
    .map(Json)
    .ok_or_else(|| not_found("job not found"))
}
