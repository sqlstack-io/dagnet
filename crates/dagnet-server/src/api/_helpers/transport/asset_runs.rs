//! `dgn server`'s reads of its asset runs for a signed-in person; refusal precedes every lookup, so unknown runs look forbidden.
use crate::api::main::transport::event_types::event_types;
use crate::api::main::transport::not_found::not_found;
use crate::api::main::transport::runs_listing::runs_listing;
use crate::api::models::{
    DefaultRole, ReadQuery, RequestId, RunEventsQuery, RunFamilyQuery, RunNodeChangesQuery,
    RunNodePath, RunNodesQuery, RunsQuery, StandaloneRunFollowQuery, WorkerCapacity,
};
use crate::api::types::{PersonAction, PersonApiHost, RunPageHost};
use crate::group_outcomes::models::JobGroupRootFailure;
use crate::lost_runs::main::{
    confirm_statements_stopped::confirm_statements_stopped,
    shared_read_person_target_lost_run_blocks,
};
use crate::lost_runs::models::{
    ConfirmStoppedRequest, ConfirmedStopped, LostRunBlock, LostRunBlocks, StaleClaimTimeout,
};
use crate::run_output::main::follow_person_output::follow_person_output;
use crate::run_output::models::OutputStore;
use crate::runs::main::lifecycle::shared_read_person_lost_run_blocks;
use crate::runs::main::person::{
    list_person_node_changes::list_person_node_changes,
    list_person_root_failures::list_person_root_failures,
    list_person_run_edges::list_person_run_edges, list_person_run_family::list_person_run_family,
    list_person_run_nodes::list_person_run_nodes, read_person_node_runs::read_person_node_runs,
    read_person_run_events::read_person_run_events,
    read_person_run_node_errors::read_person_run_node_errors,
    read_person_run_output::read_person_run_output, shared_list_person_runs,
};
use crate::runs::models::{FamilyPage, NodeRunRecord, RunEdgeRecord, RunListing, RunNodeChanges};
use crate::runs::models::{
    RunNodeErrorKey, RunNodeErrorRead, RunNodeErrorsRequest, RunNodeFailure,
};
use crate::runs::types::RunReadHost;
use crate::scheduler::models::{
    AssetNodeRecord, AssetRunEvent, AssetRunFollow, AssetRunNodes, AssetRunOutput, AssetRunRecord,
};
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
type RunQuery<Q> = (Path<(Uuid, String, Uuid)>, Query<Q>);

#[utoipa::path(get, path = "/api/control/locations/{location_id}/targets/{target}/runs", operation_id = "listPersonRuns",
    params(("location_id" = Uuid, Path), ("target" = String, Path),
        ("limit" = Option<u32>, Query, description = "Page size; defaults to 100, capped at 1000"),
        ("before_queued_at" = Option<chrono::DateTime<chrono::Utc>>, Query, description = "With before_run_id: continue after this run of the previous page"),
        ("before_run_id" = Option<Uuid>, Query),
        ("job_key" = Option<String>, Query, description = "Only runs of this job"),
        ("parent_run_id" = Option<Uuid>, Query, description = "Only direct children of this run"),
        ("latest_by" = Option<String>, Query, description = "Newest run per job or trigger, before paging. Choose job or trigger."),
        ("queued" = Option<bool>, Query, description = "List queued runs in claim order, each with its position and what it waits on"),
        ("node" = Option<String>, Query, description = "List only the runs that select this node key, newest first; pages with the before_* pair")),
    responses((status = 200, body = RunListing<AssetRunRecord>, description = "Runs newest first, or the queue in claim order, and a marker for each row of the same window that can't be read"),
        (status = 400, description = "Only one of the before_* pair was given, or a cursor or node with queued"),
        (status = 401, description = "Session rejected"),
        (status = 403, body = dagnet_api::api::models::ApiErrorBody)), security(("session" = []), ("cliSession" = [])))]
pub(crate) async fn runs<A: PersonAction, H: RunReadHost>(
    (State(store), Extension(context)): Person,
    Extension(default_role): Extension<DefaultRole>,
    (Path((location_id, target)), Query(options)): (Path<(Uuid, String)>, Query<RunsQuery>),
    (Extension(AuthenticatedPerson(principal, _)), (Extension(cache), feed)): (
        Extension<AuthenticatedPerson>,
        crate::api::types::ReadCache<
            crate::runs::types::RunsListing,
            crate::runs::types::HeldHistory<H::Record>,
        >,
    ),
) -> Result<Json<RunListing<H::Record>>, ApiError>
where
    DefaultRole: AmbientGrant<A>,
{
    let listing = runs_listing(options)?;
    Ok(Json(
        shared_list_person_runs::shared_list_person_runs::<A, H>(
            (
                &store,
                crate::changes::main::target_read_slot::target_read_slot(
                    &cache,
                    feed.as_ref().map(|f| &f.sender),
                    (location_id, &target),
                    &listing,
                ),
            ),
            (&context, principal),
            (location_id, &target, listing),
            default_role,
        )
        .await?,
    ))
}

#[utoipa::path(get, path = "/api/control/locations/{location_id}/targets/{target}/runs/{run_id}/nodes", operation_id = "listPersonRunNodes",
    params(("location_id" = Uuid, Path), ("target" = String, Path), ("run_id" = Uuid, Path), RunNodesQuery),
    responses((status = 200, body = Vec<AssetNodeRecord>), (status = 401, description = "Session rejected"),
        (status = 403, body = dagnet_api::api::models::ApiErrorBody),
        (status = 404, description = "Run not found for a person who may view the whole target")),
    security(("session" = []), ("cliSession" = [])))]
pub(crate) async fn run_nodes<A: PersonAction, H: PersonApiHost>(
    (State(store), Extension(context)): Person,
    Extension(default_role): Extension<DefaultRole>,
    (Path((location_id, target, run_id)), Query(options)): RunQuery<RunNodesQuery>,
    Extension(AuthenticatedPerson(principal, _)): Extension<AuthenticatedPerson>,
) -> Result<Json<Vec<H::NodeRecord>>, ApiError>
where
    DefaultRole: AmbientGrant<A>,
{
    found(
        list_person_run_nodes::<A, H>(
            &store,
            (&context, principal),
            (
                location_id,
                &target,
                crate::runs::models::RunNodesRead(run_id, options),
            ),
            default_role,
        )
        .await,
    )
}

#[utoipa::path(get, path = "/api/control/locations/{location_id}/targets/{target}/runs/{run_id}/node-changes", operation_id = "listPersonRunNodeChanges",
    params(("location_id" = Uuid, Path), ("target" = String, Path), ("run_id" = Uuid, Path), RunNodeChangesQuery),
    responses((status = 200, body = RunNodeChanges<AssetRunNodes>, description = "Changed nodes by run, oldest run first. Initial pages are partial: accumulate them while version and family_size match. An unpaged initial read or an invalid change cursor returns every node, marked full."),
        (status = 401, description = "Session rejected"), (status = 403, body = dagnet_api::api::models::ApiErrorBody),
        (status = 404, description = "Run not found for a person who may view the whole target")),
    security(("session" = []), ("cliSession" = [])))]
pub(crate) async fn run_node_changes<A: PersonAction, H: RunReadHost>(
    (State(store), Extension(context)): Person,
    Extension(default_role): Extension<DefaultRole>,
    (Path((location_id, target, run_id)), Query(options)): RunQuery<RunNodeChangesQuery>,
    Extension(AuthenticatedPerson(principal, _)): Extension<AuthenticatedPerson>,
) -> Result<Json<RunNodeChanges<H::RunNodes>>, ApiError>
where
    DefaultRole: AmbientGrant<A>,
{
    found(
        list_person_node_changes::<A, H>(
            &store,
            (&context, principal),
            ((location_id, &target, run_id), options),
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
pub(crate) async fn run_family<A: PersonAction, H: RunReadHost>(
    (State(store), Extension(context)): Person,
    Extension(default_role): Extension<DefaultRole>,
    (Path((location_id, target, run_id)), Query(options)): RunQuery<RunFamilyQuery>,
    Extension(AuthenticatedPerson(principal, _)): Extension<AuthenticatedPerson>,
) -> Result<Json<FamilyPage<H::Record>>, ApiError>
where
    DefaultRole: AmbientGrant<A>,
{
    found(
        list_person_run_family::<A, H>(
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
pub(crate) async fn run_root_failures<A: PersonAction, H: PersonApiHost>(
    (State(store), Extension(context)): Person,
    Extension(default_role): Extension<DefaultRole>,
    Path((location_id, target, run_id)): Path<(Uuid, String, Uuid)>,
    Extension(AuthenticatedPerson(principal, _)): Extension<AuthenticatedPerson>,
) -> Result<Json<Vec<JobGroupRootFailure>>, ApiError>
where
    DefaultRole: AmbientGrant<A>,
{
    found(
        list_person_root_failures::<A, H>(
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
pub(crate) async fn run_edges<A: PersonAction, H: PersonApiHost>(
    (State(store), Extension(context)): Person,
    Extension(default_role): Extension<DefaultRole>,
    Path((location_id, target, run_id)): Path<(Uuid, String, Uuid)>,
    Extension(AuthenticatedPerson(principal, _)): Extension<AuthenticatedPerson>,
) -> Result<Json<Vec<RunEdgeRecord>>, ApiError>
where
    DefaultRole: AmbientGrant<A>,
{
    found(
        list_person_run_edges::<A, H>(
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
pub(crate) async fn node_runs<A: PersonAction, H: PersonApiHost>(
    (State(store), Extension(context)): Person,
    Extension(default_role): Extension<DefaultRole>,
    (Path((location_id, target, node_key)), Query(options)): (
        Path<(Uuid, String, String)>,
        Query<ReadQuery>,
    ),
    Extension(AuthenticatedPerson(principal, _)): Extension<AuthenticatedPerson>,
) -> Result<Json<Vec<NodeRunRecord>>, ApiError>
where
    DefaultRole: AmbientGrant<A>,
{
    Ok(Json(
        read_person_node_runs::<H, A>(
            &store,
            (&context, principal),
            (location_id, &target, &node_key),
            (options.limit.unwrap_or(100), default_role),
        )
        .await?,
    ))
}

#[utoipa::path(get, path = "/api/control/locations/{location_id}/targets/{target}/runs/{run_id}/events", operation_id = "listPersonRunEvents",
    params(("location_id" = Uuid, Path), ("target" = String, Path), ("run_id" = Uuid, Path),
        ("after" = Option<i64>, Query, description = "Return events after this storage cursor"),
        ("limit" = Option<u32>, Query, description = "Maximum events; defaults to 1000, capped at 5000"),
        ("types" = Option<String>, Query, description = "Comma-separated event types to return, such as `node_finished`; every type when absent")),
    responses((status = 200, body = Vec<AssetRunEvent>, description = "Event metadata oldest first"),
        (status = 401, description = "Session rejected"), (status = 403, body = dagnet_api::api::models::ApiErrorBody),
        (status = 404, description = "Run not found for a person who may view the whole target")),
    security(("session" = []), ("cliSession" = [])))]
pub(crate) async fn run_events<A: PersonAction, H: PersonApiHost>(
    (State(store), Extension(context)): Person,
    Extension(default_role): Extension<DefaultRole>,
    (Path((location_id, target, run_id)), Query(options)): RunQuery<RunEventsQuery>,
    Extension(AuthenticatedPerson(principal, _)): Extension<AuthenticatedPerson>,
) -> Result<Json<Vec<H::Event>>, ApiError>
where
    DefaultRole: AmbientGrant<A>,
{
    let types = event_types(&options.types);
    let page = (
        options.after.unwrap_or(0),
        options.limit.unwrap_or(1000),
        types.as_slice(),
    );
    found(
        read_person_run_events::<A, H>(
            &store,
            (&context, principal),
            ((location_id, &target, run_id), page),
            default_role,
        )
        .await,
    )
}

#[utoipa::path(get, path = "/api/control/locations/{location_id}/targets/{target}/runs/{run_id}/output", operation_id = "readPersonRunOutput",
    params(("location_id" = Uuid, Path), ("target" = String, Path), ("run_id" = Uuid, Path)),
    responses((status = 200, body = AssetRunOutput), (status = 401, description = "Session rejected"),
        (status = 403, body = dagnet_api::api::models::ApiErrorBody, description = "Needs view.evidence on every node the run selected"),
        (status = 404, description = "Run not found for a person who may view the whole target")),
    security(("session" = []), ("cliSession" = [])))]
pub(crate) async fn run_output<A: PersonAction, H: PersonApiHost>(
    (State(store), Extension(context)): Person,
    Extension(default_role): Extension<DefaultRole>,
    Path((location_id, target, run_id)): Path<(Uuid, String, Uuid)>,
    Extension(AuthenticatedPerson(principal, _)): Extension<AuthenticatedPerson>,
) -> Result<Json<H::Output>, ApiError>
where
    DefaultRole: AmbientGrant<A>,
{
    found(
        read_person_run_output::<A, H>(
            &store,
            (&context, principal),
            ((location_id, &target, run_id), A::view_evidence()),
            default_role,
        )
        .await,
    )
}

#[utoipa::path(get, path = "/api/control/locations/{location_id}/targets/{target}/runs/{run_id}/nodes/{node_key}/error", operation_id = "readPersonRunNodeError",
    params(("location_id" = Uuid, Path), ("target" = String, Path), ("run_id" = Uuid, Path), ("node_key" = String, Path)),
    responses((status = 200, body = RunNodeFailure), (status = 401, description = "Session rejected"),
        (status = 403, body = dagnet_api::api::models::ApiErrorBody, description = "Needs view.evidence on the node"),
        (status = 404, description = "Node not found in this run")),
    security(("session" = []), ("cliSession" = [])))]
pub(crate) async fn run_node_error<A: PersonAction, H: PersonApiHost>(
    (State(store), Extension(context)): Person,
    Extension(default_role): Extension<DefaultRole>,
    Path(path): Path<RunNodePath>,
    Extension(AuthenticatedPerson(principal, _)): Extension<AuthenticatedPerson>,
) -> Result<Json<RunNodeFailure>, ApiError>
where
    DefaultRole: AmbientGrant<A>,
{
    let key = RunNodeErrorKey {
        run_id: path.run_id,
        node_key: path.node_key,
    };
    let read = read_person_run_node_errors::<A, H>(
        &store,
        ((&context, principal), default_role),
        ((path.location_id, &path.target), A::view_evidence()),
        std::slice::from_ref(&key),
    )
    .await?
    .pop()
    .ok_or_else(|| not_found("node not found in this run"))?;
    if let (Some(reason), Some(decision_id)) = (read.refusal, read.decision_id) {
        return Err(ControlError::Denied {
            reason,
            decision_id,
        }
        .into());
    }
    read.error
        .map(Json)
        .ok_or_else(|| not_found("node not found in this run"))
}

#[utoipa::path(post, path = "/api/control/locations/{location_id}/targets/{target}/node-errors", operation_id = "readPersonRunNodeErrors",
    params(("location_id" = Uuid, Path), ("target" = String, Path), ("x-dgn-csrf" = String, Header)),
    request_body = RunNodeErrorsRequest,
    responses((status = 200, body = Vec<RunNodeErrorRead>, description = "Each asked node's error, refusal, or neither when it is not in that run, in the order asked"),
        (status = 400, body = dagnet_api::api::models::ApiErrorBody, description = "Asked for none or more than 100 nodes"),
        (status = 401, description = "Session rejected")),
    security(("session" = []), ("cliSession" = [])))]
pub(crate) async fn run_node_errors<A: PersonAction, H: PersonApiHost>(
    (State(store), Extension(context)): Person,
    Path((location_id, target)): Path<(Uuid, String)>,
    Extension(AuthenticatedPerson(principal, _)): Extension<AuthenticatedPerson>,
    Json(request): Json<RunNodeErrorsRequest>,
) -> Result<Json<Vec<RunNodeErrorRead>>, ApiError>
where
    DefaultRole: AmbientGrant<A>,
{
    Ok(Json(
        read_person_run_node_errors::<A, H>(
            &store,
            ((&context, principal), DefaultRole::None),
            ((location_id, &target), A::view_evidence()),
            &request.nodes,
        )
        .await?,
    ))
}

#[utoipa::path(get, path = "/api/control/locations/{location_id}/targets/{target}/runs/{run_id}/follow", operation_id = "followPersonRun",
    params(("location_id" = Uuid, Path), ("target" = String, Path), ("run_id" = Uuid, Path), StandaloneRunFollowQuery),
    responses((status = 200, body = AssetRunFollow, description = "The run's events since the cursor given, and its output when asked; each part is authorized and audited as its own read is"),
        (status = 401, description = "Session rejected"), (status = 403, body = dagnet_api::api::models::ApiErrorBody),
        (status = 404, description = "Run not found for a person who may view the whole target")),
    security(("session" = []), ("cliSession" = [])))]
pub(crate) async fn follow_run<A: PersonAction, H: RunPageHost>(
    (State(store), Extension(context)): Person,
    (Extension(default_role), Extension(output), Extension(RequestId(request))): (
        Extension<DefaultRole>,
        Extension<Option<OutputStore>>,
        Extension<RequestId>,
    ),
    (Path((location_id, target, run_id)), Query(query)): RunQuery<H::Query>,
    Extension(AuthenticatedPerson(principal, _)): Extension<AuthenticatedPerson>,
) -> Result<Json<H::Page>, ApiError>
where
    DefaultRole: AmbientGrant<A>,
{
    let (query, cursor) = H::cursors(query);
    let person = (&context, principal);
    let run = (location_id, target.as_str(), run_id);
    let types = event_types(&query.event_types);
    let missing = || not_found("run not found");
    let page = (
        query.events_after.unwrap_or(0),
        query.events_limit.unwrap_or(1000),
        types.as_slice(),
    );
    let events = read_person_run_events::<A, H>(&store, person, (run, page), default_role)
        .await?
        .ok_or_else(missing)?;
    let section = H::section(&store, person, run, (cursor, default_role))
        .await?
        .ok_or_else(missing)?;
    let output = follow_person_output::<A>(
        &store,
        (output.as_ref(), request),
        (person, run, default_role),
        (query.output, query.output_from, query.output_limit),
    )
    .await?
    .ok_or_else(missing)?;
    Ok(Json(H::page(events, section, output)))
}

/// Queues a run of a published job for a person who may run it, narrowed by the selectors they gave, or names the waiting run it joins.
#[utoipa::path(post, path = "/api/control/runs", operation_id = "requestJobRun",
    params(("x-csrf" = String, Header)), request_body = crate::scheduler::models::AssetJobRunRequest,
    responses((status = 200, body = crate::scheduler::models::JobRunResponse, description = "The run that builds what was asked, and whether it was queued now"),
        (status = 400, body = dagnet_api::api::models::ApiErrorBody, description = "No such job, a run ID reused for another request, or selectors that leave nothing"),
        (status = 401, description = "Session rejected"),
        (status = 403, body = dagnet_api::api::models::ApiErrorBody)), security(("session" = []), ("cliSession" = [])))]
pub(crate) async fn request_job(
    (State(store), Extension(context)): Person,
    Extension(default_role): Extension<DefaultRole>,
    (Extension(AuthenticatedPerson(principal, _)), targets): (
        Extension<AuthenticatedPerson>,
        Option<Extension<crate::api::types::PublicationTargets>>,
    ),
    Json(request): Json<crate::scheduler::models::AssetJobRunRequest>,
) -> Result<Json<crate::scheduler::models::JobRunResponse>, ApiError> {
    Ok(Json(
        crate::scheduler::main::request_person_job_run::request_person_job_run(
            &store,
            (&context, principal),
            (
                &request,
                default_role,
                targets.is_some_and(|Extension(targets)| {
                    targets
                        .get(&request.target)
                        .is_some_and(|target| target.allow_named_snapshots)
                }),
            ),
        )
        .await?,
    ))
}

/// Live advertisements for a target. A person must pass Plan's target gate before any lookup.
#[utoipa::path(get, path = "/api/locations/{location_id}/targets/{target}/capacity", operation_id = "workerCapacity",
    params(("location_id" = Uuid, Path), ("target" = String, Path), ("include_offline" = Option<bool>, Query)),
    responses((status = 200, body = Vec<WorkerCapacity>, description = "Sandbox worker capacity for this target, live only by default"),
        (status = 401, description = "Session rejected"),
        (status = 403, body = dagnet_api::api::models::ApiErrorBody)), security(("session" = []), ("cliSession" = [])))]
pub(crate) async fn worker_capacity(
    (State(store), Extension(context)): Person,
    Extension(default_role): Extension<DefaultRole>,
    Extension(AuthenticatedPerson(principal, _)): Extension<AuthenticatedPerson>,
    (Path((location, target)), Query(options)): (
        Path<(Uuid, String)>,
        Query<crate::api::models::CapacityQuery>,
    ),
) -> Result<Json<Vec<WorkerCapacity>>, ApiError> {
    use crate::access::models::Action;
    use crate::api::models::CapacityReading;
    use dagnet_auth::access::main::decisions::authorize_person::authorize_person;
    use dagnet_auth::access::models::PermissionScope;
    use dagnet_control::inventory::main::worker_readings::worker_readings;
    use dagnet_store::store::main::write::write;

    let (now, readings) = write(&store, |tx| async move {
        let scope = (location, target.as_str());
        let (tx, _) = authorize_person(
            tx,
            (&context, principal),
            &PermissionScope::action(Action::JobRun, Some(scope)),
            default_role,
        )
        .await?;
        let (tx, readings) =
            worker_readings::<CapacityReading>(tx, scope, options.include_offline).await?;
        let now = tx.now;
        Ok((tx, (now, readings)))
    })
    .await?;
    Ok(Json(
        readings
            .into_iter()
            .map(
                |CapacityReading {
                     expires_at,
                     reading,
                 }| WorkerCapacity {
                    host_id: reading.host_id,
                    offline: (expires_at <= now).then_some(true),
                    enforcement: reading.enforcement,
                    last_seen_at: reading.last_seen_at,
                    unit_id: reading.unit.unit_id,
                    kind: reading.unit.kind,
                    total_capacity: reading.unit.capacity_microunits as f64 / 1_000_000.0,
                    divisible: reading.unit.divisible,
                    attributes: reading.unit.attributes,
                    memory_bytes: reading.unit.memory_bytes,
                    live_free_bytes: reading.unit.live_free_bytes,
                },
            )
            .collect(),
    ))
}

/// What a run request would build now, without queuing it.
#[utoipa::path(post, path = "/api/control/runs/plan", operation_id = "planJobRun",
    params(("x-csrf" = String, Header)), request_body = crate::scheduler::models::AssetJobRunRequest,
    responses((status = 200, body = crate::scheduler::models::JobPlanResponse, description = "The generation the run would start on, the nodes it would build, and the waiting run it would join"),
        (status = 400, body = dagnet_api::api::models::ApiErrorBody, description = "No such job, or selectors that leave nothing"),
        (status = 401, description = "Session rejected"),
        (status = 403, body = dagnet_api::api::models::ApiErrorBody)), security(("session" = []), ("cliSession" = [])))]
pub(crate) async fn plan_job(
    (State(store), Extension(context)): Person,
    Extension(default_role): Extension<DefaultRole>,
    (Extension(AuthenticatedPerson(principal, _)), targets): (
        Extension<AuthenticatedPerson>,
        Option<Extension<crate::api::types::PublicationTargets>>,
    ),
    Json(request): Json<crate::scheduler::models::AssetJobRunRequest>,
) -> Result<Json<crate::scheduler::models::JobPlanResponse>, ApiError> {
    let allow_named_snapshots = targets.is_some_and(|Extension(targets)| {
        targets
            .get(&request.target)
            .is_some_and(|target| target.allow_named_snapshots)
    });
    Ok(Json(
        crate::scheduler::main::plan_person_job_run::plan_person_job_run(
            &store,
            (&context, principal),
            (&request, default_role, allow_named_snapshots),
        )
        .await?,
    ))
}

#[utoipa::path(get, path = "/api/control/locations/{location_id}/targets/{target}/runs/{run_id}/lost-run-blocks", operation_id = "readPersonLostRunBlocks",
    params(("location_id" = Uuid, Path), ("target" = String, Path), ("run_id" = Uuid, Path)),
    responses((status = 200, body = LostRunBlocks, description = "The lost runs still blocking nodes the run failed with R015, and the nodes it still blocks if it is lost itself"),
        (status = 401, description = "Session rejected"), (status = 403, body = dagnet_api::api::models::ApiErrorBody),
        (status = 404, description = "Run not found for a person who may view the whole target")),
    security(("session" = []), ("cliSession" = [])))]
pub(crate) async fn run_lost_run_blocks<A: PersonAction, H: RunPageHost>(
    (State(store), Extension(context)): Person,
    (Extension(default_role), Extension(limit)): (
        Extension<DefaultRole>,
        Extension<StaleClaimTimeout>,
    ),
    Path((location_id, target, run_id)): Path<(Uuid, String, Uuid)>,
    (Extension(AuthenticatedPerson(principal, _)), (Extension(cache), feed)): (
        Extension<AuthenticatedPerson>,
        crate::api::types::ReadCache<(Uuid, StaleClaimTimeout), LostRunBlocks>,
    ),
) -> Result<Json<H::Blocks>, ApiError>
where
    DefaultRole: AmbientGrant<A>,
{
    found(
        shared_read_person_lost_run_blocks::shared_read_person_lost_run_blocks::<A, H>(
            (
                &store,
                crate::changes::main::target_read_slot::target_read_slot(
                    &cache,
                    feed.as_ref().map(|f| &f.sender),
                    (location_id, &target),
                    &(run_id, limit),
                ),
            ),
            (&context, principal),
            (location_id, &target, run_id),
            (default_role, limit),
        )
        .await
        .map(|blocks| blocks.map(H::Blocks::from)),
    )
}

#[utoipa::path(get, path = "/api/control/locations/{location_id}/targets/{target}/lost-run-blocks", operation_id = "listPersonLostRunBlocks",
    params(("location_id" = Uuid, Path), ("target" = String, Path)),
    responses((status = 200, body = Vec<LostRunBlock>, description = "Every lost run still blocking nodes on the target, the oldest loss first"),
        (status = 401, description = "Session rejected"),
        (status = 403, body = dagnet_api::api::models::ApiErrorBody)), security(("session" = []), ("cliSession" = [])))]
pub(crate) async fn target_lost_run_blocks<A: PersonAction, H: RunPageHost>(
    (State(store), Extension(context)): Person,
    (Extension(default_role), Extension(limit)): (
        Extension<DefaultRole>,
        Extension<StaleClaimTimeout>,
    ),
    Path((location_id, target)): Path<(Uuid, String)>,
    (Extension(AuthenticatedPerson(principal, _)), (Extension(cache), feed)): (
        Extension<AuthenticatedPerson>,
        crate::api::types::ReadCache<StaleClaimTimeout, Vec<LostRunBlock>>,
    ),
) -> Result<Json<Vec<H::Block>>, ApiError>
where
    DefaultRole: AmbientGrant<A>,
{
    Ok(
        Json(
            shared_read_person_target_lost_run_blocks::shared_read_person_target_lost_run_blocks::<
                A,
                H,
            >(
                (
                    &store,
                    crate::changes::main::target_read_slot::target_read_slot(
                        &cache,
                        feed.as_ref().map(|f| &f.sender),
                        (location_id, &target),
                        &limit,
                    ),
                ),
                (&context, principal),
                (location_id, &target),
                (default_role, limit),
            )
            .await?
            .into_iter()
            .map(H::Block::from)
            .collect(),
        ),
    )
}

#[utoipa::path(post, path = "/api/control/runs/{run_id}/confirm-stopped", operation_id = "confirmStatementsStopped",
    params(("run_id" = Uuid, Path), ("x-csrf" = String, Header)), request_body = ConfirmStoppedRequest,
    responses((status = 200, body = ConfirmedStopped, description = "The nodes the confirmation cleared; replaying it returns them again with applied false"),
        (status = 400, body = dagnet_api::api::models::ApiErrorBody, description = "The run wasn't found, wasn't lost, no longer blocks a node, or the reason is empty"),
        (status = 401, description = "Session rejected"),
        (status = 403, body = dagnet_api::api::models::ApiErrorBody)), security(("session" = []), ("cliSession" = [])))]
pub(crate) async fn confirm_stopped<H: crate::runs::types::RunHost>(
    (State(store), Extension(context)): Person,
    Extension(AuthenticatedPerson(principal, _)): Extension<AuthenticatedPerson>,
    Path(run_id): Path<Uuid>,
    Json(request): Json<ConfirmStoppedRequest>,
) -> Result<Json<ConfirmedStopped>, ApiError> {
    Ok(Json(
        confirm_statements_stopped::<H>(&store, (&context, Some(principal)), (run_id, &request))
            .await?,
    ))
}

/// Refuses an ad-hoc run: `dgn server` runs only published jobs.
pub(crate) async fn run_change_refused() -> ApiError {
    ControlError::Invalid(crate::access::constants::RUN_CHANGES_UNAVAILABLE.into()).into()
}

/// A read of one run: 404 when it is not in this location and target.
fn found<T>(read: Result<Option<T>, ControlError>) -> Result<Json<T>, ApiError> {
    read?.map(Json).ok_or_else(|| not_found("run not found"))
}
