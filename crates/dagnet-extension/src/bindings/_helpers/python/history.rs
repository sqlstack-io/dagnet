//! The installed server uses the same run records as the command reader.
use crate::bindings::models::Run;
use axum::{
    Extension, Json, Router,
    extract::{Path, Query, State},
    routing::get,
};
use dagnet_api::api::errors::ApiError;
use dagnet_auth::credentials::models::{AuditContext, AuthenticatedPerson};
use dagnet_server::{
    access::{
        main::{authorize_listing::authorize_listing, row_in_target::row_in_target},
        models::{Action, TargetRow},
    },
    api::{
        main::transport::{not_found::not_found, output_lines_route::output_lines_route},
        models::DefaultRole,
    },
    evidence::main::sensitive_run_read::sensitive_run_read,
    runs::{
        main::history::{list_runs::list_runs, run_family::run_family},
        types::RunsListing,
    },
};
use dagnet_store::store::{
    main::{begin::begin, commit::commit, query::query},
    models::{ControlStore, Parameter, TransactionMode},
};
use serde_json::{Value, json};
use uuid::Uuid;

type Reader = (
    State<ControlStore>,
    (Extension<AuditContext>, Extension<AuthenticatedPerson>),
    Extension<DefaultRole>,
);
const FIELDS: &str = "r.selection_json";

#[derive(serde::Deserialize)]
struct Page {
    limit: Option<u32>,
    before_queued_at: Option<chrono::DateTime<chrono::Utc>>,
    before_run_id: Option<Uuid>,
}

pub(super) fn routes() -> Router<ControlStore> {
    Router::new()
        .nest(
            "/api/control/locations/{location_id}/targets/{target}",
            Router::new()
                .route("/runs", get(list))
                .route("/runs/{run}/family", get(family))
                .route("/runs/{run}/nodes", get(nodes))
                .route("/runs/{run}/root-failures", get(roots))
                .route("/runs/{run}/nodes/{node}/error", get(error)),
        )
        .merge(output_lines_route::<Action>())
}

async fn list(
    (State(store), (Extension(context), Extension(person)), Extension(role)): Reader,
    Path((location, target)): Path<(Uuid, String)>,
    Query(page): Query<Page>,
) -> Result<Json<Value>, ApiError> {
    let scope = (location, target.as_str());
    let (tx, _) = authorize_listing::<Action>(
        begin(&store, TransactionMode::Read).await?,
        (&context, person.0),
        scope,
        role,
    )
    .await?;
    let listing = RunsListing::Newest(
        page.limit.unwrap_or(100),
        page.before_queued_at.zip(page.before_run_id),
    );
    let (tx, (runs, unreadable)) = list_runs::<Run>(tx, scope, &listing, FIELDS).await?;
    commit(tx).await?;
    Ok(Json(json!({"runs":runs,"unreadable":unreadable})))
}

type Scope = (Uuid, String, Uuid);
async fn authorized(
    (State(store), (Extension(context), Extension(person)), Extension(role)): Reader,
    (location, target, run): &Scope,
) -> Result<dagnet_store::store::models::ControlTransaction, ApiError> {
    row_in_target::<Action>(
        &store,
        (&context, person.0),
        ((*location, target), TargetRow::Run(*run)),
        role,
    )
    .await?
    .ok_or_else(|| not_found("run not found"))
}

async fn family(
    reader: Reader,
    Path(scope): Path<Scope>,
) -> Result<Json<dagnet_server::runs::models::FamilyPage<Run>>, ApiError> {
    let tx = authorized(reader, &scope).await?;
    let (tx, page) = run_family(tx, (scope.0, &scope.1), (scope.2, None), FIELDS).await?;
    commit(tx).await?;
    page.map(Json).ok_or_else(|| not_found("run not found"))
}

async fn nodes(
    reader: Reader,
    Path(scope): Path<Scope>,
) -> Result<Json<Vec<dagnet_store::store::types::Row>>, ApiError> {
    let tx = authorized(reader, &scope).await?;
    let (tx,rows)=query(tx,"SELECT node_key, status, kind, started_at, ended_at, writes FROM {prefix}run_nodes WHERE run_id=$1 ORDER BY node_key",vec![Parameter::Id(scope.2)]).await?;
    commit(tx).await?;
    Ok(Json(rows))
}

/// Only group runs have blocked members. Asset jobs are single runs.
async fn roots(reader: Reader, Path(scope): Path<Scope>) -> Result<Json<Value>, ApiError> {
    let tx = authorized(reader, &scope).await?;
    commit(tx).await?;
    Ok(Json(json!([])))
}

#[derive(serde::Deserialize)]
struct FailedNode {
    location_id: Uuid,
    target: String,
    run: Uuid,
    node: String,
}

async fn error(
    (State(store), (Extension(context), Extension(person)), Extension(role)): Reader,
    Path(FailedNode {
        location_id: location,
        target,
        run,
        node,
    }): Path<FailedNode>,
) -> Result<Json<Value>, ApiError> {
    sensitive_run_read(&store,(&context,person.0),((location,&target,run),role,Action::ViewEvidence),(("node.error",async |tx,_|{
        let (tx,rows)=query(tx,"SELECT node_key,error_code FROM {prefix}run_nodes WHERE run_id=$1 AND node_key=$2 AND status='failed'",vec![Parameter::Id(run),Parameter::Text(node.clone())]).await?;
        Ok((tx,rows.into_iter().next()))
    },|_|json!({"node":node})),None)).await?.flatten().map(|row|Json(json!(row))).ok_or_else(||not_found("failed node not found"))
}
