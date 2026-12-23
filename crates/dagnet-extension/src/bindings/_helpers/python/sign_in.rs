//! The standalone host supplies its own names to the shared sign-in and administration routes.
use dagnet_core::redaction::main::redact_text::redact_text;
use dagnet_server::access::models::Action;
use dagnet_server::api::main::identity::{
    configure::configure, publish_group_roles::publish_group_roles,
};
use dagnet_server::api::main::transport::person_routes::person_routes;
use dagnet_server::api::models::{ApiAuthentication, BrowserNames, LoginPage};
use dagnet_store::store::{errors::ControlError, models::ControlStore};
use std::net::SocketAddr;

pub(super) const PAGE: LoginPage = LoginPage {
    product: "DagNet",
    command: "dgn",
    browser: BrowserNames {
        session_cookie: "__Host-dgn-session",
        csrf_cookie: "__Host-dgn-csrf",
        csrf_header: "x-dgn-csrf",
        key_prefix: "dgnk_",
    },
    return_cookie: "__Host-dgn-cli-return",
    flow_cookie: "__Host-dgn-oidc",
    username_header: "x-dgn-user",
    principal_prefix: b"dagnet:trusted-proxy-principal:",
};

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
        .merge(super::history::routes())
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
