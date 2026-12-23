use crate::actions::Action;
use crate::proxy::test_types::RunRequest;
use axum::{
    Extension, Json,
    extract::{Path, State},
};
use dagnet_api::api::errors::ApiError;
use dagnet_auth::{
    access::{main::decisions::begin_authorized::begin_authorized, models::PermissionScope},
    credentials::models::{AuditContext, AuthenticatedPerson},
};
use dagnet_server::{
    access::main::authorize_listing::authorize_listing,
    api::models::DefaultRole,
    runs::{main::history::list_runs::list_runs, types::RunsListing},
};
use dagnet_store::store::{
    main::{begin::begin, commit::commit},
    models::{ControlStore, TransactionMode},
};
use serde_json::{Value, json};
use uuid::Uuid;

pub(crate) async fn list(
    State(store): State<ControlStore>,
    Path((location, target)): Path<(Uuid, String)>,
    Extension(context): Extension<AuditContext>,
    Extension(person): Extension<AuthenticatedPerson>,
    Extension(role): Extension<DefaultRole>,
) -> Result<Json<Value>, ApiError> {
    let transaction = begin(&store, TransactionMode::Read).await?;
    let (transaction, _) =
        authorize_listing::<Action>(transaction, (&context, person.0), (location, &target), role)
            .await?;
    let (transaction, (runs, unreadable)) = list_runs::<Value>(
        transaction,
        (location, &target),
        &RunsListing::Newest(100, None),
        ("r.run_id AS id", "'node'"),
    )
    .await?;
    commit(transaction).await?;
    Ok(Json(json!({"runs":runs,"unreadable":unreadable})))
}
pub(crate) async fn request(
    State(store): State<ControlStore>,
    Extension(context): Extension<AuditContext>,
    Extension(person): Extension<AuthenticatedPerson>,
    Extension(role): Extension<DefaultRole>,
    Json(body): Json<RunRequest>,
) -> Result<(), ApiError> {
    let scope = PermissionScope::action(Action::JobRun, Some((body.location_id, &body.target)));
    let (transaction, _) = begin_authorized(
        (&store, TransactionMode::Write),
        (&context, person.0),
        &scope,
        role,
    )
    .await?;
    commit(transaction).await?;
    Ok(())
}
