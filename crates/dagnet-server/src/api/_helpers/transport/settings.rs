use crate::api::models::{LoginMode, ServerSettings};
use crate::api::types::ServerConfiguration;
use crate::health::main::read_installation::read_installation;
use axum::extract::State;
use axum::{Extension, Json};
use dagnet_api::api::errors::ApiError;
use dagnet_auth::access::types::AccessAction;
use dagnet_auth::credentials::models::{AuditContext, AuthenticatedPerson};
use dagnet_store::store::models::ControlStore;
#[utoipa::path(get, path = "/api/admin/server", operation_id = "readServerSettings",
    responses((status = 200, body = ServerSettings), (status = 401, description = "Session rejected"),
        (status = 403, body = dagnet_api::api::models::ApiErrorBody)), security(("session" = []), ("cliSession" = [])))]
pub(crate) async fn server<A: AccessAction + Send + Sync, F: ServerConfiguration>(
    (State(store), Extension(context)): (State<ControlStore>, Extension<AuditContext>),
    (Extension(facts), Extension(login_mode)): (Extension<F>, Extension<LoginMode>),
    Extension(AuthenticatedPerson(principal, _)): Extension<AuthenticatedPerson>,
) -> Result<Json<ServerSettings>, ApiError> {
    let installation = read_installation::<A>(&store, (&context, principal)).await?;
    Ok(Json(facts.settings(&store, login_mode, installation)))
}

/// Each target's artifact store; only administrators read where the server keeps its files, as with the server's settings.
#[utoipa::path(get, path = "/api/admin/artifact-stores", operation_id = "readArtifactStores",
    responses((status = 200, body = Vec<crate::run_output::models::ArtifactStoreSource>, description = "Each target's artifact store, as configured and probed just now; never its credentials"),
        (status = 401, description = "Session rejected"), (status = 403, body = dagnet_api::api::models::ApiErrorBody)),
    security(("session" = []), ("cliSession" = [])))]
pub(crate) async fn artifact_stores<A: AccessAction + Send + Sync>(
    (State(store), Extension(context)): (State<ControlStore>, Extension<AuditContext>),
    targets: Option<Extension<crate::api::types::PublicationTargets>>,
    Extension(AuthenticatedPerson(principal, _)): Extension<AuthenticatedPerson>,
) -> Result<Json<Vec<crate::run_output::models::ArtifactStoreSource>>, ApiError> {
    read_installation::<A>(&store, (&context, principal)).await?;
    let Some(Extension(targets)) = targets else {
        return Ok(Json(Vec::new()));
    };
    let mut sources = Vec::with_capacity(targets.len());
    for (target, publication) in targets.iter() {
        sources.push(
            crate::run_output::main::describe_output_store::describe_output_store(
                target,
                &publication.objects,
            )
            .await,
        );
    }
    Ok(Json(sources))
}
