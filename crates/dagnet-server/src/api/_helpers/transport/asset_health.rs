//! `dgn server`'s problems and target health for a signed-in person.
use crate::access::models::Action;
use crate::api::models::DefaultRole;
use crate::declarations::models::ServerPoolCaps;
use crate::health::main::failing_forwarding::failing_forwarding;
use crate::health::models::ServerHealth;
use crate::location_health::models::ProblemFact;
use crate::node_states::models::NoExtra;
use crate::problems::main::read_person_location_health::read_person_location_health;
use crate::problems::main::read_person_problems::read_person_problems;
use crate::problems::models::{PersonLocationHealth, PlatformProblems};
use crate::scheduler::models::{AssetLocationState, AssetReport, AssetRunHost};
use axum::{
    Extension, Json,
    extract::{Path, State},
};
use dagnet_api::api::errors::ApiError;
use dagnet_auth::credentials::models::{AuditContext, AuthenticatedPerson};
use uuid::Uuid;

/// A standalone target's health as people read it.
type AssetTargetHealth =
    PersonLocationHealth<AssetLocationState, ProblemFact, NoExtra, AssetReport, NoExtra>;
use dagnet_store::store::models::ControlStore;

#[utoipa::path(get, path = "/api/control/platform/problems", operation_id = "readPersonPlatformProblems",
    responses((status = 200, body = PlatformProblems<AssetLocationState, NoExtra>, description = "Live scheduler state, and locations that went quiet, late ticks and trigger problems of targets the person lists"),
        (status = 401, description = "Session rejected")), security(("session" = []), ("cliSession" = [])))]
pub(crate) async fn problems(
    State(store): State<ControlStore>,
    (Extension(default_role), Extension(health)): (Extension<DefaultRole>, Extension<ServerHealth>),
    Extension(AuthenticatedPerson(principal, _)): Extension<AuthenticatedPerson>,
) -> Result<Json<PlatformProblems<AssetLocationState, NoExtra>>, ApiError> {
    Ok(Json(PlatformProblems {
        failing_forwarding: failing_forwarding(&health),
        ..read_person_problems::<Action, _>(&store, &AssetRunHost, principal, default_role).await?
    }))
}

#[utoipa::path(get, path = "/api/control/locations/{location_id}/targets/{target}/health", operation_id = "readPersonLocationHealth",
    params(("location_id" = Uuid, Path), ("target" = String, Path)),
    responses((status = 200, body = PersonLocationHealth<AssetLocationState, ProblemFact, NoExtra, AssetReport, NoExtra>, description = "This target's state and the newest check-ins of its location agent"),
        (status = 401, description = "Session rejected"),
        (status = 403, body = dagnet_api::api::models::ApiErrorBody)), security(("session" = []), ("cliSession" = [])))]
pub(crate) async fn health(
    (State(store), Extension(context)): (State<ControlStore>, Extension<AuditContext>),
    (Extension(default_role), Extension(caps)): (Extension<DefaultRole>, Extension<ServerPoolCaps>),
    Path((location_id, target)): Path<(Uuid, String)>,
    Extension(AuthenticatedPerson(principal, _)): Extension<AuthenticatedPerson>,
) -> Result<Json<AssetTargetHealth>, ApiError> {
    Ok(Json(
        read_person_location_health::<Action, _>(
            &store,
            (&AssetRunHost, (&context, principal)),
            (location_id, &target),
            (default_role, &caps),
        )
        .await?,
    ))
}
