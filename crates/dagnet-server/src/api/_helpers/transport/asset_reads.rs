//! `dgn server`'s reads of its published jobs, triggers and snapshots for a signed-in person; refusal precedes every lookup.
use crate::access::main::list_role_definitions::list_role_definitions;
use crate::access::models::Action;
use crate::access::models::{RoleOverview, RoleOverviewGrant};
use crate::access::types::RoleDescriptions;
use crate::api::main::transport::not_found::not_found;
use crate::api::models::Republisher;
use crate::api::models::{BrowserOrigin, DefaultRole, ReadQuery};
use crate::api::types::{PersonAction, PersonApiHost, ProjectReadHost};
use crate::declarations::main::list_person_jobs::list_person_jobs;
use crate::declarations::main::list_person_triggers::list_person_triggers;
use crate::declarations::main::read_person_job::read_person_job;
use crate::declarations::main::read_person_node_code::read_person_node_code;
use crate::declarations::main::read_person_providers::read_person_providers;
use crate::declarations::models::{
    JobDetailRecord, JobRecord, NodeCode, PersonTriggerRecord, ProvidersRead,
    ServerJobConcurrencyCaps,
};
use crate::node_states::models::NodeStateCache;
use crate::runs::models::{SelectionEvaluation, SelectionQuery};
use crate::runs::types::SelectionHost;
use crate::scheduler::models::AssetDocument;
use crate::scheduler::models::AssetRunHost;
use crate::scheduler::models::{SensorEventChoice, SensorEventsQuery};
use crate::sensors::main::read_person_sensor::read_person_sensor;
use crate::sensors::main::read_person_sensor_events::read_person_sensor_events;
use crate::sensors::models::PersonSensorState;
use crate::snapshots::main::list_person_snapshots::list_person_snapshots;
use crate::snapshots::models::{PublishedSnapshot, SnapshotNames};
use axum::{
    Extension, Json,
    extract::{Path, Query, State},
};
use dagnet_api::api::errors::ApiError;
use dagnet_auth::access::types::AmbientGrant;
use dagnet_auth::credentials::models::{AuditContext, AuthenticatedPerson};
use dagnet_store::store::errors::ControlError;
use dagnet_store::store::models::ControlStore;
use uuid::Uuid;

type Person = (State<ControlStore>, Extension<AuditContext>);

fn snapshot_target(
    targets: &crate::api::types::PublicationTargets,
    location_id: Uuid,
    target: String,
) -> dagnet_store::snapshots::models::Target {
    dagnet_store::snapshots::models::Target {
        location_id,
        allow_named_snapshots: targets
            .get(&target)
            .is_some_and(|config| config.allow_named_snapshots),
        target,
    }
}

#[utoipa::path(get, path = "/api/control/locations/{location_id}/targets/{target}/snapshot-names/{name}", operation_id = "readNamedProject",
    params(("location_id" = Uuid, Path), ("target" = String, Path), ("name" = String, Path)),
    responses((status = 200, body = crate::declarations::models::NamedProject), (status = 401, description = "Session rejected"),
        (status = 403, body = dagnet_api::api::models::ApiErrorBody)), security(("session" = []), ("cliSession" = [])))]
pub(crate) async fn named_project(
    (State(store), Extension(context)): Person,
    (Extension(default_role), Extension(targets), Extension(caps)): (
        Extension<DefaultRole>,
        Extension<crate::api::types::PublicationTargets>,
        Extension<ServerJobConcurrencyCaps>,
    ),
    Path((location_id, target, name)): Path<(Uuid, String, String)>,
    Extension(AuthenticatedPerson(principal, _)): Extension<AuthenticatedPerson>,
) -> Result<Json<crate::declarations::models::NamedProject>, ApiError> {
    let scope = snapshot_target(&targets, location_id, target);
    Ok(Json(
        crate::declarations::main::read_named_project::read_named_project(
            &store,
            (&context, principal),
            (&scope, &name),
            (default_role, &caps),
        )
        .await?,
    ))
}

#[utoipa::path(get, path = "/api/control/locations/{location_id}/targets/{target}/snapshot-names/{name}/nodes/{node_key}", operation_id = "readNamedNode",
    params(("location_id" = Uuid, Path), ("target" = String, Path), ("name" = String, Path), ("node_key" = String, Path)),
    responses((status = 200, body = crate::declarations::models::NamedNode), (status = 401, description = "Session rejected"),
        (status = 403, body = dagnet_api::api::models::ApiErrorBody), (status = 404, description = "No such node in this snapshot")), security(("session" = []), ("cliSession" = [])))]
pub(crate) async fn named_node(
    (State(store), Extension(context)): Person,
    (Extension(default_role), Extension(targets)): (
        Extension<DefaultRole>,
        Extension<crate::api::types::PublicationTargets>,
    ),
    Path(path): Path<crate::api::models::NamedNodePath>,
    Extension(AuthenticatedPerson(principal, _)): Extension<AuthenticatedPerson>,
) -> Result<Json<crate::declarations::models::NamedNode>, ApiError> {
    let crate::api::models::NamedNodePath {
        location_id,
        target,
        name,
        node_key: key,
    } = path;
    let target = snapshot_target(&targets, location_id, target);
    let (tx, id, keys) =
        crate::snapshots::main::authorized_named_snapshot::authorized_named_snapshot(
            &store,
            (&context, principal),
            (&target, &name),
            default_role,
        )
        .await?;
    if !keys.contains(&key) {
        return Err(not_found("node"));
    }
    let (tx, code) = crate::declarations::main::node_code::node_code(tx, id, &key).await?;
    let (tx, runs) = crate::runs::main::person::node_runs::node_runs::<AssetRunHost>(
        tx,
        (location_id, &target.target, &key),
        50,
        Some(&name),
    )
    .await?;
    dagnet_store::store::main::commit::commit(tx).await?;
    Ok(Json(crate::declarations::models::NamedNode { code, runs }))
}

#[utoipa::path(get, path = "/api/control/locations/{location_id}/targets/{target}/snapshot-names/{name}/selection", operation_id = "evaluateNamedSelection",
    params(("location_id" = Uuid, Path), ("target" = String, Path), ("name" = String, Path),
        ("select" = Option<String>, Query), ("exclude" = Option<String>, Query),
        ("offset" = Option<u32>, Query), ("limit" = Option<u32>, Query)),
    responses((status = 200, body = SelectionEvaluation), (status = 401, description = "Session rejected"),
        (status = 403, body = dagnet_api::api::models::ApiErrorBody)), security(("session" = []), ("cliSession" = [])))]
pub(crate) async fn named_selection(
    (State(store), Extension(context)): Person,
    (Extension(default_role), Extension(targets)): (
        Extension<DefaultRole>,
        Extension<crate::api::types::PublicationTargets>,
    ),
    (Path((location_id, target, name)), Query(query)): (
        Path<(Uuid, String, String)>,
        Query<SelectionQuery>,
    ),
    Extension(AuthenticatedPerson(principal, _)): Extension<AuthenticatedPerson>,
) -> Result<Json<SelectionEvaluation>, ApiError> {
    let target = snapshot_target(&targets, location_id, target);
    let (tx, id, _) = crate::snapshots::main::authorized_named_snapshot::authorized_named_snapshot(
        &store,
        (&context, principal),
        (&target, &name),
        default_role,
    )
    .await?;
    let scope = (location_id, target.target.as_str());
    let (tx, publication) = AssetRunHost.publication(tx, (scope, id)).await?;
    let (tx, keys) = AssetRunHost
        .evaluate(tx, (scope, &publication), (&query.select, &query.exclude))
        .await?;
    dagnet_store::store::main::commit::commit(tx).await?;
    Ok(Json(
        crate::runs::main::requests::selection_page::selection_page::<AssetRunHost>(
            Some(id),
            keys,
            &query,
        )?,
    ))
}

#[utoipa::path(get, path = "/api/control/locations/{location_id}/targets/{target}/snapshot-names", operation_id = "listSnapshotNames",
    params(("location_id" = Uuid, Path), ("target" = String, Path)),
    responses((status = 200, body = SnapshotNames), (status = 401, description = "Session rejected"),
        (status = 403, body = dagnet_api::api::models::ApiErrorBody)), security(("session" = []), ("cliSession" = [])))]
pub(crate) async fn snapshot_names(
    (State(store), Extension(context)): Person,
    (Extension(default_role), Extension(targets)): (
        Extension<DefaultRole>,
        Extension<crate::api::types::PublicationTargets>,
    ),
    Path((location_id, target)): Path<(Uuid, String)>,
    Extension(AuthenticatedPerson(principal, _)): Extension<AuthenticatedPerson>,
) -> Result<Json<SnapshotNames>, ApiError> {
    let scope = snapshot_target(&targets, location_id, target);
    Ok(Json(
        crate::snapshots::main::list_snapshot_names::list_snapshot_names(
            &store,
            (&context, principal),
            &scope,
            default_role,
        )
        .await?,
    ))
}

#[utoipa::path(get, path = "/api/control/locations/{location_id}/targets/{target}/publication-groups", operation_id = "listPublicationGroups",
    params(("location_id" = Uuid, Path), ("target" = String, Path)),
    responses((status = 200, body = [crate::snapshots::models::PublicationGroup]), (status = 401, description = "Session rejected"),
        (status = 403, body = dagnet_api::api::models::ApiErrorBody)), security(("session" = []), ("cliSession" = [])))]
pub(crate) async fn publication_groups(
    (State(store), Extension(context)): Person,
    Extension(default_role): Extension<DefaultRole>,
    Path((location_id, target)): Path<(Uuid, String)>,
    Extension(AuthenticatedPerson(principal, _)): Extension<AuthenticatedPerson>,
) -> Result<Json<Vec<crate::snapshots::models::PublicationGroup>>, ApiError> {
    Ok(Json(
        crate::snapshots::main::list_publication_groups::list_publication_groups(
            &store,
            (&context, principal),
            (location_id, &target),
            default_role,
        )
        .await?,
    ))
}

#[utoipa::path(get, path = "/api/control/locations/{location_id}/targets/{target}/publication-history", operation_id = "listPersonPublications",
    params(("location_id" = Uuid, Path), ("target" = String, Path), ("limit" = Option<u32>, Query, description = "Newest first, serving first when unfiltered; defaults to 20, capped at 100"),
        ("name" = Option<String>, Query, description = "Snapshot name, including folder snapshots under default"),
        ("before_generation" = Option<i64>, Query, description = "Exclusive target_generation from the last row")),
    responses((status = 200, body = [crate::snapshots::models::PublicationSummary]), (status = 401, description = "Session rejected"),
        (status = 403, body = dagnet_api::api::models::ApiErrorBody)), security(("session" = []), ("cliSession" = [])))]
pub(crate) async fn publication_history(
    (State(store), Extension(context)): Person,
    Extension(default_role): Extension<DefaultRole>,
    (Path((location_id, target)), Query(options)): (
        Path<(Uuid, String)>,
        Query<crate::snapshots::models::PublicationQuery>,
    ),
    Extension(AuthenticatedPerson(principal, _)): Extension<AuthenticatedPerson>,
) -> Result<Json<Vec<crate::snapshots::models::PublicationSummary>>, ApiError> {
    crate::snapshots::main::list_person_publications::list_person_publications(
        &store,
        (&context, principal),
        ((location_id, &target), options),
        default_role,
    )
    .await
    .map(Json)
    .map_err(Into::into)
}

#[utoipa::path(get, path = "/api/control/locations/{location_id}/targets/{target}/jobs", operation_id = "listPersonJobs",
    params(("location_id" = Uuid, Path), ("target" = String, Path)),
    responses((status = 200, body = [JobRecord<AssetDocument>]), (status = 401, description = "Session rejected"),
        (status = 403, body = dagnet_api::api::models::ApiErrorBody)), security(("session" = []), ("cliSession" = [])))]
pub(crate) async fn jobs<A: PersonAction, H: PersonApiHost>(
    (State(store), Extension(context)): Person,
    (Extension(default_role), Extension(caps)): (
        Extension<DefaultRole>,
        Extension<ServerJobConcurrencyCaps>,
    ),
    Path((location_id, target)): Path<(Uuid, String)>,
    Extension(AuthenticatedPerson(principal, _)): Extension<AuthenticatedPerson>,
) -> Result<Json<Vec<JobRecord<H::ShownWork>>>, ApiError>
where
    DefaultRole: AmbientGrant<A>,
{
    Ok(Json(
        list_person_jobs::<A, H>(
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
pub(crate) async fn roles<A: RoleDescriptions>(
    (State(store), Extension(context)): Person,
    Path((location_id, target)): Path<(Uuid, String)>,
    Extension(AuthenticatedPerson(principal, _)): Extension<AuthenticatedPerson>,
) -> Result<Json<Vec<RoleOverview<RoleOverviewGrant<A>>>>, ApiError> {
    Ok(Json(
        list_role_definitions::<A>(&store, (&context, principal), (location_id, &target)).await?,
    ))
}

#[utoipa::path(get, path = "/api/control/locations/{location_id}/targets/{target}/providers", operation_id = "readPersonProviders",
    params(("location_id" = Uuid, Path), ("target" = String, Path)),
    responses((status = 200, body = ProvidersRead, description = "Declared providers without setting values"), (status = 401, description = "Session rejected"),
        (status = 403, body = dagnet_api::api::models::ApiErrorBody)), security(("session" = []), ("cliSession" = [])))]
pub(crate) async fn providers<A: PersonAction, H: PersonApiHost>(
    (State(store), Extension(context)): Person,
    Extension(default_role): Extension<DefaultRole>,
    Path((location_id, target)): Path<(Uuid, String)>,
    Extension(AuthenticatedPerson(principal, _)): Extension<AuthenticatedPerson>,
) -> Result<Json<ProvidersRead>, ApiError>
where
    DefaultRole: AmbientGrant<A>,
{
    Ok(Json(
        read_person_providers::<A, H>(
            &store,
            (&context, principal),
            (location_id, &target),
            default_role,
        )
        .await?,
    ))
}

#[utoipa::path(get, path = "/api/control/locations/{location_id}/targets/{target}/nodes/{node_key}/code", operation_id = "readPersonNodeCode",
    params(("location_id" = Uuid, Path), ("target" = String, Path), ("node_key" = String, Path)),
    responses((status = 200, body = NodeCode, description = "The node's file, its lines and their text, as the current snapshot published them"),
        (status = 401, description = "Session rejected"), (status = 403, body = dagnet_api::api::models::ApiErrorBody),
        (status = 404, description = "No such node the person may view, or no source published for it")),
    security(("session" = []), ("cliSession" = [])))]
pub(crate) async fn node_code(
    (State(store), Extension(context)): Person,
    Extension(default_role): Extension<DefaultRole>,
    Path((location_id, target, node_key)): Path<(Uuid, String, String)>,
    Extension(AuthenticatedPerson(principal, _)): Extension<AuthenticatedPerson>,
) -> Result<Json<NodeCode>, ApiError> {
    read_person_node_code::<Action>(
        &store,
        (&context, principal),
        (location_id, &target, &node_key),
        default_role,
    )
    .await?
    .map(Json)
    .ok_or_else(|| not_found("node source"))
}

#[utoipa::path(get, path = "/api/control/locations/{location_id}/targets/{target}/snapshots", operation_id = "listPersonSnapshots",
    params(("location_id" = Uuid, Path), ("target" = String, Path),
        ("limit" = Option<u32>, Query, description = "Maximum recent publications; defaults to 20, capped at 100")),
    responses((status = 200, body = [PublishedSnapshot<AssetDocument>], description = "Publications newest first, each with its changed nodes and roles"),
        (status = 401, description = "Session rejected"),
        (status = 403, body = dagnet_api::api::models::ApiErrorBody)), security(("session" = []), ("cliSession" = [])))]
pub(crate) async fn snapshots<A: PersonAction, H: ProjectReadHost>(
    (State(store), Extension(context)): Person,
    Extension(default_role): Extension<DefaultRole>,
    (Path((location_id, target)), Query(options)): (Path<(Uuid, String)>, Query<ReadQuery>),
    Extension(AuthenticatedPerson(principal, _)): Extension<AuthenticatedPerson>,
) -> Result<Json<Vec<H::Snapshot>>, ApiError>
where
    DefaultRole: AmbientGrant<A>,
{
    Ok(Json(
        list_person_snapshots::<A, H>(
            &store,
            (&context, principal),
            ((location_id, &target), options.limit.unwrap_or(20)),
            default_role,
        )
        .await?
        .into_iter()
        .map(H::Snapshot::from)
        .collect(),
    ))
}

#[utoipa::path(get, path = "/api/control/locations/{location_id}/targets/{target}/snapshot-documents/{kind}", operation_id = "readPersonSnapshotDocument",
    params(("location_id" = Uuid, Path), ("target" = String, Path), ("kind" = String, Path, description = "A document kind the host serves at target level"),
        ("If-None-Match" = Option<String>, Header, description = "The ETag of a document already read")),
    responses((status = 200, body = serde_json::Value, description = "The current snapshot's document of this kind; its ETag is the snapshot id"),
        (status = 304, description = "The current snapshot is still the one If-None-Match names"),
        (status = 401, description = "Session rejected"), (status = 403, body = dagnet_api::api::models::ApiErrorBody),
        (status = 404, description = "No such target-level kind, no current snapshot, or no document of this kind in it")),
    security(("session" = []), ("cliSession" = [])))]
pub(crate) async fn snapshot_document<A: PersonAction, H: PersonApiHost>(
    (State(store), Extension(context)): Person,
    Extension(default_role): Extension<DefaultRole>,
    (Path((location_id, target, kind)), headers): (
        Path<(Uuid, String, String)>,
        axum::http::HeaderMap,
    ),
    Extension(AuthenticatedPerson(principal, _)): Extension<AuthenticatedPerson>,
) -> Result<axum::response::Response, ApiError>
where
    DefaultRole: AmbientGrant<A>,
{
    if !H::TARGET_DOCUMENTS.contains(&kind.as_str()) {
        return Err(not_found("snapshot document"));
    }
    let Some((snapshot_id, document)) =
        crate::snapshots::main::read_person_target_document::read_person_target_document::<A>(
            &store,
            (&context, principal),
            (location_id, &target, &kind),
            default_role,
        )
        .await?
    else {
        return Err(not_found("snapshot document"));
    };
    let body = serde_json::to_vec(&document)
        .map_err(|error| ControlError::Invalid(format!("snapshot document: {error}")))?;
    crate::api::main::transport::cached_json::cached_json(
        crate::api::models::CachedJson {
            etag: Some(format!("\"{snapshot_id}\"")),
            body: body.into(),
        },
        &headers,
    )
}

#[utoipa::path(get, path = "/api/control/locations/{location_id}/targets/{target}/triggers", operation_id = "listPersonTriggers",
    params(("location_id" = Uuid, Path), ("target" = String, Path)),
    responses((status = 200, body = [PersonTriggerRecord<AssetDocument>], description = "Published triggers with their newest tick"), (status = 401, description = "Session rejected"),
        (status = 403, body = dagnet_api::api::models::ApiErrorBody)), security(("session" = []), ("cliSession" = [])))]
pub(crate) async fn triggers<A: PersonAction, H: PersonApiHost>(
    (State(store), Extension(context)): Person,
    Extension(default_role): Extension<DefaultRole>,
    Path((location_id, target)): Path<(Uuid, String)>,
    Extension(AuthenticatedPerson(principal, _)): Extension<AuthenticatedPerson>,
) -> Result<Json<Vec<PersonTriggerRecord<H::Trigger>>>, ApiError>
where
    DefaultRole: AmbientGrant<A>,
{
    Ok(Json(
        list_person_triggers::<A, H>(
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
pub(crate) async fn sensor_state<A: PersonAction, H: PersonApiHost>(
    (State(store), Extension(context)): Person,
    Extension(default_role): Extension<DefaultRole>,
    (Path((location_id, target, trigger_id)), Query(options)): (
        Path<(Uuid, String, Uuid)>,
        Query<ReadQuery>,
    ),
    Extension(AuthenticatedPerson(principal, _)): Extension<AuthenticatedPerson>,
) -> Result<Json<PersonSensorState>, ApiError>
where
    DefaultRole: AmbientGrant<A>,
{
    read_person_sensor::<A, H::Sensor>(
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
pub(crate) async fn job<A: PersonAction, H: PersonApiHost>(
    (State(store), Extension(context)): Person,
    (Extension(default_role), Extension(caps)): (
        Extension<DefaultRole>,
        Extension<ServerJobConcurrencyCaps>,
    ),
    Path((location_id, target, job_key)): Path<(Uuid, String, String)>,
    Extension(AuthenticatedPerson(principal, _)): Extension<AuthenticatedPerson>,
) -> Result<Json<JobDetailRecord<H::ShownWork, H::Variables>>, ApiError>
where
    DefaultRole: AmbientGrant<A>,
{
    read_person_job::<A, H>(
        &store,
        (&context, principal),
        (location_id, &target, &job_key),
        (default_role, &caps),
    )
    .await?
    .map(Json)
    .ok_or_else(|| not_found("job not found"))
}

#[utoipa::path(get, path = "/api/control/locations/{location_id}/targets/{target}/sensors/{name}/events", operation_id = "readPersonSensorEvents",
    params(("location_id" = Uuid, Path), ("target" = String, Path), ("name" = String, Path), SensorEventsQuery),
    responses((status = 200, body = AssetDocument, description = "The published sensor and the chosen events, newest first; reading them changes nothing"),
        (status = 400, body = dagnet_api::api::models::ApiErrorBody, description = "More than one of latest, event and run"),
        (status = 401, description = "Session rejected"),
        (status = 403, body = dagnet_api::api::models::ApiErrorBody),
        (status = 409, body = dagnet_api::api::models::ApiErrorBody, description = "No such sensor, event or matching run, and why")),
    security(("session" = []), ("cliSession" = [])))]
pub(crate) async fn sensor_events<A: PersonAction, H: ProjectReadHost>(
    (State(store), Extension(context)): Person,
    (Extension(default_role), origin): (Extension<DefaultRole>, Option<Extension<BrowserOrigin>>),
    (Path((location_id, target, name)), Query(options)): (
        Path<(Uuid, String, String)>,
        Query<SensorEventsQuery>,
    ),
    Extension(AuthenticatedPerson(principal, _)): Extension<AuthenticatedPerson>,
) -> Result<Json<H::Trial>, ApiError>
where
    DefaultRole: AmbientGrant<A>,
{
    let choice = SensorEventChoice::try_from(options)?;
    let origin = origin.map(|Extension(BrowserOrigin(origin))| origin);
    let conflict = |message: String| ApiError {
        status: axum::http::StatusCode::CONFLICT,
        message,
        decision_id: None,
        code: None,
        field: None,
        cause: None,
    };
    match read_person_sensor_events::<A, H>(
        &store,
        (&context, principal),
        ((location_id, &target), (&name, &choice)),
        (default_role, origin.as_deref()),
    )
    .await
    {
        Ok(trial) => trial.map(Json).map_err(conflict),
        Err(ControlError::Invalid(why)) if H::INVALID_TRIAL_IS_CONFLICT => Err(conflict(why)),
        Err(error) => Err(error.into()),
    }
}

#[utoipa::path(get, path = "/api/control/locations/{location_id}/targets/{target}/discovered",
    operation_id = "readDiscovered",
    params(("location_id" = Uuid, Path), ("target" = String, Path)),
    responses((status = 200, body = Option<crate::discovered_sets::models::DiscoveredReadback>), (status = 401, description = "Session rejected"),
        (status = 403, body = dagnet_api::api::models::ApiErrorBody)), security(("session" = []), ("cliSession" = [])))]
pub(crate) async fn discovered<A: PersonAction>(
    (State(store), Extension(context)): Person,
    Extension(default_role): Extension<DefaultRole>,
    Path((location_id, target)): Path<(Uuid, String)>,
    Republisher(principal): Republisher,
) -> Result<Json<Option<crate::discovered_sets::models::DiscoveredReadback>>, ApiError>
where
    DefaultRole: AmbientGrant<A>,
{
    Ok(Json(
        crate::discovered_sets::main::read_person_discovered::read_person_discovered::<A>(
            &store,
            (&context, principal),
            (location_id, &target),
            default_role,
        )
        .await?,
    ))
}

#[utoipa::path(get, path = "/api/control/locations/{location_id}/targets/{target}/nodes", operation_id = "listPersonCatalogNodes",
    params(("location_id" = Uuid, Path), ("target" = String, Path),
        ("If-None-Match" = Option<String>, Header, description = "An ETag from an earlier response; 304 when the snapshot is unchanged")),
    responses((status = 200, body = Vec<crate::scheduler::models::AssetNode>, description = "Every asset and check of the current snapshot without its state, which node-states serves; empty before the first publication",
            headers(("ETag" = String, description = "\"<snapshot_id>\"; absent before the first publication"))),
        (status = 304, description = "Unchanged since the If-None-Match ETag", headers(("ETag" = String))),
        (status = 401, description = "Session rejected"),
        (status = 403, body = dagnet_api::api::models::ApiErrorBody)), security(("session" = []), ("cliSession" = [])))]
pub(crate) async fn nodes<A: PersonAction, H: PersonApiHost>(
    (Extension(cache), Extension(context)): (Extension<NodeStateCache<H>>, Extension<AuditContext>),
    Extension(default_role): Extension<DefaultRole>,
    (Path((location_id, target)), headers): (Path<(Uuid, String)>, axum::http::HeaderMap),
    Extension(AuthenticatedPerson(principal, _)): Extension<AuthenticatedPerson>,
) -> Result<axum::response::Response, ApiError>
where
    DefaultRole: AmbientGrant<A>,
{
    let listing =
        crate::node_states::main::list_person_catalog_nodes::list_person_catalog_nodes::<A, H>(
            &cache,
            (&context, principal),
            (location_id, &target),
            default_role,
        )
        .await?;
    crate::api::main::transport::cached_json::cached_json(listing, &headers)
}

#[utoipa::path(get, path = "/api/control/locations/{location_id}/targets/{target}/node-states", operation_id = "readPersonNodeStates",
    params(("location_id" = Uuid, Path), ("target" = String, Path)),
    responses((status = 200, body = crate::node_states::models::NodeStatesRecord<crate::scheduler::models::AssetNodeState, crate::node_states::models::NoExtra>, description = "Every current node's latest success or failure at the state version node_status events continue from"),
        (status = 401, description = "Session rejected"),
        (status = 403, body = dagnet_api::api::models::ApiErrorBody)), security(("session" = []), ("cliSession" = [])))]
pub(crate) async fn node_states<A: PersonAction, H: PersonApiHost>(
    (Extension(cache), Extension(context)): (Extension<NodeStateCache<H>>, Extension<AuditContext>),
    Extension(default_role): Extension<DefaultRole>,
    Path((location_id, target)): Path<(Uuid, String)>,
    Extension(AuthenticatedPerson(principal, _)): Extension<AuthenticatedPerson>,
) -> Result<axum::response::Response, ApiError>
where
    DefaultRole: AmbientGrant<A>,
{
    let states =
        crate::node_states::main::read_person_node_states::read_person_node_states::<A, H>(
            &cache,
            (&context, principal),
            (location_id, &target),
            default_role,
        )
        .await?;
    crate::api::main::transport::cached_json::cached_json(states, &axum::http::HeaderMap::new())
}
