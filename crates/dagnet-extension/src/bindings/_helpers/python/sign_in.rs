//! The standalone host supplies its own names to the shared sign-in and administration routes.
use dagnet_core::redaction::main::redact_text::redact_text;
use dagnet_server::access::models::Action;
use dagnet_server::api::constants::STANDALONE_LOGIN_PAGE;
use dagnet_server::api::main::identity::{
    configure::configure, publish_group_roles::publish_group_roles,
};
use dagnet_server::api::main::transport::person_routes::person_routes;
use dagnet_server::api::models::{ApiAuthentication, LoginPage};
use dagnet_store::store::{errors::ControlError, models::ControlStore};
use std::net::SocketAddr;

pub(super) const PAGE: LoginPage = STANDALONE_LOGIN_PAGE;

pub(super) async fn routes(
    store: &ControlStore,
    authentication: ApiAuthentication,
    address: SocketAddr,
    targets: dagnet_server::api::types::PublicationTargets,
) -> Result<axum::Router<ControlStore>, ControlError> {
    let publisher = dagnet_server::api::main::transport::publisher_routes::publisher_routes(store);
    let people = person_routes::<
        Action,
        crate::bindings::models::StandaloneFacts,
        crate::bindings::models::StandaloneWatch,
    >(PAGE.browser.key_prefix, redact_text)
        .merge(dagnet_server::api::main::transport::standalone_run_routes::standalone_run_routes())
        .merge(dagnet_server::api::main::transport::standalone_read_routes::standalone_read_routes())
        .merge(dagnet_server::api::main::transport::publication_approval_routes::publication_approval_routes(Action::SnapshotPublish)).nest(
        "/api/v1/locations/{location_id}/targets/{target}/session-snapshots",
        publisher,
    );
    let (_, routes, groups) = configure::<Action, ()>(
        (people, Default::default(), PAGE),
        store,
        (authentication, Default::default()),
        address,
    )
    .await?;
    publish_group_roles(store, &groups).await?;
    Ok(routes.layer(axum::Extension(targets)))
}
