//! `dgn server`'s selection reads for a signed-in person: evaluate selectors, list what they can name, the project's variables and past runs.
use std::collections::BTreeSet;

use crate::api::models::DefaultRole;
use crate::api::types::PersonAction;
use crate::runs::main::requests::evaluate_selection::evaluate_selection;
use crate::runs::main::requests::read_person_past_runs::read_person_past_runs;
use crate::runs::main::requests::read_selection_variables::read_selection_variables;
use crate::runs::main::requests::read_selection_vocabulary::read_selection_vocabulary;
use crate::runs::models::{
    PastRunsQuery, PastRunsRead, SelectionEvaluation, SelectionQuery, SelectionVariables,
};
use crate::runs::types::SelectionHost;
use crate::scheduler::models::AssetVocabulary;
use axum::{
    Extension, Json,
    extract::{Path, Query, State},
};
use dagnet_api::api::errors::ApiError;
use dagnet_auth::access::types::AmbientGrant;
use dagnet_auth::credentials::models::{AuditContext, AuthenticatedPerson};
use dagnet_store::store::models::ControlStore;
use std::sync::Arc;
use uuid::Uuid;

#[utoipa::path(get, path = "/api/control/locations/{location_id}/targets/{target}/selection", operation_id = "evaluateSelection",
    params(("location_id" = Uuid, Path), ("target" = String, Path),
        ("select" = Option<String>, Query, description = "Space-separated selectors, as `dgn build -s` takes them; empty selects every node"),
        ("exclude" = Option<String>, Query, description = "Space-separated selectors, as `--exclude` takes them"),
        ("offset" = Option<u32>, Query, description = "Sorted keys to skip"),
        ("limit" = Option<u32>, Query, description = "Page size; defaults to 1,000, clamped to 1..10,000")),
    responses((status = 200, body = SelectionEvaluation, description = "The selected keys, or why the selectors are refused"),
        (status = 400, body = dagnet_api::api::models::ApiErrorBody),
        (status = 401, description = "Session rejected"), (status = 403, body = dagnet_api::api::models::ApiErrorBody)),
    security(("session" = []), ("cliSession" = [])))]
pub(crate) async fn evaluate<A: PersonAction, H: SelectionHost>(
    (State(store), Extension(context), Extension(host)): (
        State<ControlStore>,
        Extension<AuditContext>,
        Extension<Arc<H>>,
    ),
    (Path((location_id, target)), Query(query)): (Path<(Uuid, String)>, Query<SelectionQuery>),
    Extension(AuthenticatedPerson(principal, _)): Extension<AuthenticatedPerson>,
    Extension(default_role): Extension<DefaultRole>,
) -> Result<Json<SelectionEvaluation>, ApiError>
where
    DefaultRole: AmbientGrant<A>,
{
    Ok(Json(
        evaluate_selection::<A, H>(
            &store,
            (host.as_ref(), (&context, principal)),
            ((location_id, &target), &query),
            default_role,
        )
        .await?,
    ))
}

#[utoipa::path(get, path = "/api/control/locations/{location_id}/targets/{target}/selection/vocabulary", operation_id = "readSelectionVocabulary",
    params(("location_id" = Uuid, Path), ("target" = String, Path)),
    responses((status = 200, body = AssetVocabulary),
        (status = 401, description = "Session rejected"), (status = 403, body = dagnet_api::api::models::ApiErrorBody)),
    security(("session" = []), ("cliSession" = [])))]
pub(crate) async fn vocabulary<A: PersonAction, H: SelectionHost>(
    (State(store), Extension(context), Extension(host)): (
        State<ControlStore>,
        Extension<AuditContext>,
        Extension<Arc<H>>,
    ),
    Path((location_id, target)): Path<(Uuid, String)>,
    Extension(AuthenticatedPerson(principal, _)): Extension<AuthenticatedPerson>,
    Extension(default_role): Extension<DefaultRole>,
) -> Result<Json<H::Vocabulary>, ApiError>
where
    DefaultRole: AmbientGrant<A>,
{
    Ok(Json(
        read_selection_vocabulary::<A, H>(
            &store,
            (host.as_ref(), (&context, principal)),
            (location_id, &target),
            default_role,
        )
        .await?,
    ))
}

#[utoipa::path(get, path = "/api/control/locations/{location_id}/targets/{target}/selection/variables", operation_id = "readSelectionVariables",
    params(("location_id" = Uuid, Path), ("target" = String, Path)),
    responses((status = 200, body = SelectionVariables, description = "Empty: asset projects declare no variables"),
        (status = 401, description = "Session rejected"), (status = 403, body = dagnet_api::api::models::ApiErrorBody)),
    security(("session" = []), ("cliSession" = [])))]
pub(crate) async fn variables<A: PersonAction, H: SelectionHost>(
    (State(store), Extension(context), Extension(host)): (
        State<ControlStore>,
        Extension<AuditContext>,
        Extension<Arc<H>>,
    ),
    Path((location_id, target)): Path<(Uuid, String)>,
    Extension(AuthenticatedPerson(principal, _)): Extension<AuthenticatedPerson>,
    Extension(default_role): Extension<DefaultRole>,
) -> Result<Json<SelectionVariables>, ApiError>
where
    DefaultRole: AmbientGrant<A>,
{
    Ok(Json(
        read_selection_variables::<A, H>(
            &store,
            (host.as_ref(), (&context, principal)),
            (location_id, &target),
            default_role,
        )
        .await?,
    ))
}

#[utoipa::path(get, path = "/api/control/locations/{location_id}/targets/{target}/selection/runs", operation_id = "readPastRuns",
    params(("location_id" = Uuid, Path), ("target" = String, Path),
        ("ids" = Option<String>, Query, description = "Comma-separated run IDs, each full or a unique prefix of at least 8 characters")),
    responses((status = 200, body = PastRunsRead<serde_json::Value>, description = "Asset selectors name no past runs: empty for no IDs, otherwise an error"),
        (status = 401, description = "Session rejected"), (status = 403, body = dagnet_api::api::models::ApiErrorBody)),
    security(("session" = []), ("cliSession" = [])))]
pub(crate) async fn past_runs<A: PersonAction, H: SelectionHost>(
    (State(store), Extension(context), Extension(host)): (
        State<ControlStore>,
        Extension<AuditContext>,
        Extension<Arc<H>>,
    ),
    (Path((location_id, target)), Query(query)): (Path<(Uuid, String)>, Query<PastRunsQuery>),
    Extension(AuthenticatedPerson(principal, _)): Extension<AuthenticatedPerson>,
    Extension(default_role): Extension<DefaultRole>,
) -> Result<Json<PastRunsRead<H::PastRun>>, ApiError>
where
    DefaultRole: AmbientGrant<A>,
{
    let ids: BTreeSet<String> = query
        .ids
        .split(',')
        .map(str::trim)
        .filter(|id| !id.is_empty())
        .map(str::to_owned)
        .collect();
    Ok(Json(
        read_person_past_runs::<A, H>(
            &store,
            (host.as_ref(), (&context, principal)),
            ((location_id, &target), &ids),
            default_role,
        )
        .await?,
    ))
}
