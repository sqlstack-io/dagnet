//! `dgn server`'s reads of its asset runs for a signed-in person; refusal precedes every lookup, so unknown runs look forbidden.
use crate::access::models::Action;
use crate::api::main::transport::not_found::not_found;
use crate::api::main::transport::runs_listing::runs_listing;
use crate::api::models::{DefaultRole, ReadQuery, RunFamilyQuery, RunNodeChangesQuery, RunsQuery};
use crate::group_outcomes::models::JobGroupRootFailure;
use crate::runs::main::person::{
    list_person_node_changes::list_person_node_changes,
    list_person_root_failures::list_person_root_failures,
    list_person_run_edges::list_person_run_edges, list_person_run_family::list_person_run_family,
    list_person_run_nodes::list_person_run_nodes, list_person_runs::list_person_runs,
    read_person_node_runs::read_person_node_runs,
};
use crate::runs::models::{FamilyPage, NodeRunRecord, RunEdgeRecord, RunListing, RunNodeChanges};
use crate::scheduler::models::{AssetNodeRecord, AssetRunHost, AssetRunNodes, AssetRunRecord};
use axum::{
    Extension, Json,
    extract::{Path, Query, State},
};
use dagnet_api::api::errors::ApiError;
use dagnet_auth::credentials::models::{AuditContext, AuthenticatedPerson};
use dagnet_store::store::errors::ControlError;
use dagnet_store::store::models::ControlStore;
use uuid::Uuid;

type Person = (State<ControlStore>, Extension<AuditContext>);

#[utoipa::path(get, path = "/api/control/locations/{location_id}/targets/{target}/runs", operation_id = "listPersonRuns",
    params(("location_id" = Uuid, Path), ("target" = String, Path),
        ("limit" = Option<u32>, Query, description = "Page size; defaults to 100, capped at 1000"),
        ("before_queued_at" = Option<chrono::DateTime<chrono::Utc>>, Query, description = "With before_run_id: continue after this run of the previous page"),
        ("before_run_id" = Option<Uuid>, Query),
        ("queued" = Option<bool>, Query, description = "List queued runs in claim order, each with its position and what it waits on"),
        ("node" = Option<String>, Query, description = "List only the runs that select this node key, newest first; pages with the before_* pair")),
    responses((status = 200, body = RunListing<AssetRunRecord>, description = "Runs newest first, or the queue in claim order, and a marker for each row of the same window that can't be read"),
        (status = 400, description = "Only one of the before_* pair was given, or a cursor or node with queued"),
        (status = 401, description = "Session rejected"),
        (status = 403, body = dagnet_api::api::models::ApiErrorBody)), security(("session" = []), ("cliSession" = [])))]
pub(crate) async fn runs(
    (State(store), Extension(context)): Person,
    Extension(default_role): Extension<DefaultRole>,
    (Path((location_id, target)), Query(options)): (Path<(Uuid, String)>, Query<RunsQuery>),
    Extension(AuthenticatedPerson(principal, _)): Extension<AuthenticatedPerson>,
) -> Result<Json<RunListing<AssetRunRecord>>, ApiError> {
    let listing = runs_listing(options)?;
    Ok(Json(
        list_person_runs::<Action, AssetRunHost>(
            &store,
            (&context, principal),
            (location_id, &target, listing),
            default_role,
        )
        .await?,
    ))
}

#[utoipa::path(get, path = "/api/control/locations/{location_id}/targets/{target}/runs/{run_id}/nodes", operation_id = "listPersonRunNodes",
    params(("location_id" = Uuid, Path), ("target" = String, Path), ("run_id" = Uuid, Path)),
    responses((status = 200, body = Vec<AssetNodeRecord>), (status = 401, description = "Session rejected"),
        (status = 403, body = dagnet_api::api::models::ApiErrorBody),
        (status = 404, description = "Run not found for a person who may view the whole target")),
    security(("session" = []), ("cliSession" = [])))]
pub(crate) async fn run_nodes(
    (State(store), Extension(context)): Person,
    Extension(default_role): Extension<DefaultRole>,
    Path((location_id, target, run_id)): Path<(Uuid, String, Uuid)>,
    Extension(AuthenticatedPerson(principal, _)): Extension<AuthenticatedPerson>,
) -> Result<Json<Vec<AssetNodeRecord>>, ApiError> {
    found(
        list_person_run_nodes::<Action, AssetRunHost>(
            &store,
            (&context, principal),
            (location_id, &target, run_id),
            default_role,
        )
        .await,
    )
}

#[utoipa::path(get, path = "/api/control/locations/{location_id}/targets/{target}/runs/{run_id}/node-changes", operation_id = "listPersonRunNodeChanges",
    params(("location_id" = Uuid, Path), ("target" = String, Path), ("run_id" = Uuid, Path), RunNodeChangesQuery),
    responses((status = 200, body = RunNodeChanges<AssetRunNodes>, description = "The nodes of the run and of each of its member runs changed since `since`, by run, oldest run first; every node, marked full, without `since` or when the server can't answer from it"),
        (status = 401, description = "Session rejected"), (status = 403, body = dagnet_api::api::models::ApiErrorBody),
        (status = 404, description = "Run not found for a person who may view the whole target")),
    security(("session" = []), ("cliSession" = [])))]
pub(crate) async fn run_node_changes(
    (State(store), Extension(context)): Person,
    Extension(default_role): Extension<DefaultRole>,
    (Path((location_id, target, run_id)), Query(options)): (
        Path<(Uuid, String, Uuid)>,
        Query<RunNodeChangesQuery>,
    ),
    Extension(AuthenticatedPerson(principal, _)): Extension<AuthenticatedPerson>,
) -> Result<Json<RunNodeChanges<AssetRunNodes>>, ApiError> {
    found(
        list_person_node_changes::<Action, AssetRunHost>(
            &store,
            (&context, principal),
            ((location_id, &target, run_id), options.since),
            default_role,
        )
        .await,
    )
}

#[utoipa::path(get, path = "/api/control/locations/{location_id}/targets/{target}/runs/{run_id}/family", operation_id = "readPersonRunFamily",
    params(("location_id" = Uuid, Path), ("target" = String, Path), ("run_id" = Uuid, Path), RunFamilyQuery),
    responses((status = 200, body = FamilyPage<AssetRunRecord>, description = "The run, its group run, its member runs, the run it reruns and its reruns: the ids of all of them, newest first, and the runs changed since `since`; every run, marked full, without `since` or when it is newer than the family's version"),
        (status = 401, description = "Session rejected"), (status = 403, body = dagnet_api::api::models::ApiErrorBody),
        (status = 404, description = "Run not found in this location and target")),
    security(("session" = []), ("cliSession" = [])))]
pub(crate) async fn run_family(
    (State(store), Extension(context)): Person,
    Extension(default_role): Extension<DefaultRole>,
    (Path((location_id, target, run_id)), Query(options)): (
        Path<(Uuid, String, Uuid)>,
        Query<RunFamilyQuery>,
    ),
    Extension(AuthenticatedPerson(principal, _)): Extension<AuthenticatedPerson>,
) -> Result<Json<FamilyPage<AssetRunRecord>>, ApiError> {
    found(
        list_person_run_family::<Action, AssetRunHost>(
            &store,
            (&context, principal),
            ((location_id, &target, run_id), options.since),
            default_role,
        )
        .await,
    )
}

#[utoipa::path(get, path = "/api/control/locations/{location_id}/targets/{target}/runs/{run_id}/root-failures", operation_id = "listPersonRunRootFailures",
    params(("location_id" = Uuid, Path), ("target" = String, Path), ("run_id" = Uuid, Path)),
    responses((status = 200, body = Vec<JobGroupRootFailure>, description = "A group run's root failures by job and node, each with the other jobs and the nodes held back because of it; empty while no member has failed"),
        (status = 401, description = "Session rejected"), (status = 403, body = dagnet_api::api::models::ApiErrorBody),
        (status = 404, description = "Run not found for a person who may view the whole target")),
    security(("session" = []), ("cliSession" = [])))]
pub(crate) async fn run_root_failures(
    (State(store), Extension(context)): Person,
    Extension(default_role): Extension<DefaultRole>,
    Path((location_id, target, run_id)): Path<(Uuid, String, Uuid)>,
    Extension(AuthenticatedPerson(principal, _)): Extension<AuthenticatedPerson>,
) -> Result<Json<Vec<JobGroupRootFailure>>, ApiError> {
    found(
        list_person_root_failures::<Action, AssetRunHost>(
            &store,
            (&context, principal),
            (location_id, &target, run_id),
            default_role,
        )
        .await,
    )
}

#[utoipa::path(get, path = "/api/control/locations/{location_id}/targets/{target}/runs/{run_id}/edges", operation_id = "listPersonRunEdges",
    params(("location_id" = Uuid, Path), ("target" = String, Path), ("run_id" = Uuid, Path)),
    responses((status = 200, body = Vec<RunEdgeRecord>, description = "Lineage between the run's nodes, and its member runs' for a group, from the snapshots they were pinned to"),
        (status = 401, description = "Session rejected"), (status = 403, body = dagnet_api::api::models::ApiErrorBody),
        (status = 404, description = "Run not found for a person who may view the whole target")),
    security(("session" = []), ("cliSession" = [])))]
pub(crate) async fn run_edges(
    (State(store), Extension(context)): Person,
    Extension(default_role): Extension<DefaultRole>,
    Path((location_id, target, run_id)): Path<(Uuid, String, Uuid)>,
    Extension(AuthenticatedPerson(principal, _)): Extension<AuthenticatedPerson>,
) -> Result<Json<Vec<RunEdgeRecord>>, ApiError> {
    found(
        list_person_run_edges::<Action, AssetRunHost>(
            &store,
            (&context, principal),
            (location_id, &target, run_id),
            default_role,
        )
        .await,
    )
}

#[utoipa::path(get, path = "/api/control/locations/{location_id}/targets/{target}/nodes/{node_key}/runs", operation_id = "listPersonNodeRuns",
    params(("location_id" = Uuid, Path), ("target" = String, Path), ("node_key" = String, Path),
        ("limit" = Option<u32>, Query, description = "Maximum recent runs; defaults to 100, capped at 1000")),
    responses((status = 200, body = Vec<NodeRunRecord>, description = "Runs that built the node, newest first"),
        (status = 401, description = "Session rejected"),
        (status = 403, body = dagnet_api::api::models::ApiErrorBody)), security(("session" = []), ("cliSession" = [])))]
pub(crate) async fn node_runs(
    (State(store), Extension(context)): Person,
    Extension(default_role): Extension<DefaultRole>,
    (Path((location_id, target, node_key)), Query(options)): (
        Path<(Uuid, String, String)>,
        Query<ReadQuery>,
    ),
    Extension(AuthenticatedPerson(principal, _)): Extension<AuthenticatedPerson>,
) -> Result<Json<Vec<NodeRunRecord>>, ApiError> {
    Ok(Json(
        read_person_node_runs::<Action>(
            &store,
            (&context, principal),
            (location_id, &target, &node_key),
            (options.limit.unwrap_or(100), default_role),
        )
        .await?,
    ))
}

/// Refuses each change to a run: the asset scheduler starts, cancels and retries runs itself until `dgn server` can.
pub(crate) async fn run_change_refused() -> ApiError {
    ControlError::Invalid(crate::access::constants::RUN_CHANGES_UNAVAILABLE.into()).into()
}

/// A read of one run: 404 when it is not in this location and target.
fn found<T>(read: Result<Option<T>, ControlError>) -> Result<Json<T>, ApiError> {
    read?.map(Json).ok_or_else(|| not_found("run not found"))
}
