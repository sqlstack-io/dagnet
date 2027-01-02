//! `dgn server`'s problems and target health for a signed-in person.
use crate::acknowledgements::types::AcknowledgementHost;
use crate::api::models::DefaultRole;
use crate::declarations::models::ServerJobConcurrencyCaps;
use crate::health::main::failing_forwarding::failing_forwarding;
use crate::health::models::ServerHealth;
use crate::location_health::models::ProblemFact;
use crate::node_states::models::NoExtra;
use crate::problems::main::read_person_problems::read_person_problems;
use crate::problems::main::shared_read_person_location_health;
use crate::problems::models::{PersonLocationHealth, PlatformProblems};
use crate::problems::types::{ProblemHost, TargetHealth};
use crate::scheduler::models::{AssetLocationState, AssetReport};
use axum::{
    Extension, Json,
    extract::{Path, State},
};
use dagnet_api::api::errors::ApiError;
use dagnet_auth::access::types::AmbientGrant;
use dagnet_auth::credentials::models::{AuditContext, AuthenticatedPerson};
use std::sync::Arc;
use uuid::Uuid;

use dagnet_store::store::models::ControlStore;

#[utoipa::path(get, path = "/api/control/platform/problems", operation_id = "readPersonPlatformProblems",
    responses((status = 200, body = PlatformProblems<AssetLocationState, NoExtra>, description = "Live scheduler state, and locations that went quiet, late ticks and trigger problems of targets the person lists"),
        (status = 401, description = "Session rejected")), security(("session" = []), ("cliSession" = [])))]
pub(crate) async fn problems<A: AcknowledgementHost, H: ProblemHost>(
    (State(store), Extension(host)): (State<ControlStore>, Extension<Arc<H>>),
    (Extension(default_role), Extension(health)): (Extension<DefaultRole>, Extension<ServerHealth>),
    Extension(AuthenticatedPerson(principal, _)): Extension<AuthenticatedPerson>,
) -> Result<Json<PlatformProblems<H::State, H::Problems>>, ApiError>
where
    DefaultRole: AmbientGrant<A>,
{
    Ok(Json(PlatformProblems {
        failing_forwarding: failing_forwarding(&health),
        ..read_person_problems::<A, H>(&store, host.as_ref(), principal, default_role).await?
    }))
}

#[utoipa::path(get, path = "/api/control/locations/{location_id}/targets/{target}/health", operation_id = "readPersonLocationHealth",
    params(("location_id" = Uuid, Path), ("target" = String, Path)),
    responses((status = 200, body = PersonLocationHealth<AssetLocationState, ProblemFact, NoExtra, AssetReport, NoExtra>, description = "This target's state and the newest check-ins of its location worker"),
        (status = 401, description = "Session rejected"),
        (status = 403, body = dagnet_api::api::models::ApiErrorBody)), security(("session" = []), ("cliSession" = [])))]
pub(crate) async fn health<A: AcknowledgementHost, H: ProblemHost>(
    (State(store), Extension(context), Extension(host)): (
        State<ControlStore>,
        Extension<AuditContext>,
        Extension<Arc<H>>,
    ),
    (Extension(default_role), Extension(caps)): (
        Extension<DefaultRole>,
        Extension<ServerJobConcurrencyCaps>,
    ),
    Path((location_id, target)): Path<(Uuid, String)>,
    (Extension(AuthenticatedPerson(principal, _)), (Extension(cache), feed)): (
        Extension<AuthenticatedPerson>,
        crate::api::types::ReadCache<(), crate::problems::types::RecentReports<H::Report>>,
    ),
) -> Result<Json<TargetHealth<H>>, ApiError>
where
    DefaultRole: AmbientGrant<A>,
{
    Ok(Json(
        shared_read_person_location_health::shared_read_person_location_health::<A, H>(
            (
                &store,
                crate::changes::main::target_read_slot::target_read_slot(
                    &cache,
                    feed.as_ref().map(|f| &f.sender),
                    (location_id, &target),
                    &(),
                ),
            ),
            (host.as_ref(), (&context, principal)),
            (location_id, &target),
            (default_role, &caps),
        )
        .await?,
    ))
}
