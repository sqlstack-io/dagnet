use crate::actions::Action;
use crate::proxy::test_types::TestApi;
use axum::{
    Extension, Router,
    extract::ConnectInfo,
    routing::{get, post},
};
use dagnet_auth::access::main::service_accounts::create_service_account::create_service_account;
use dagnet_auth::access::models::BuiltinRole;
use dagnet_auth::access::models::{IssuedServiceKey, NewServiceAccount, ServiceAccountAuthority};
use dagnet_auth::credentials::models::AuditContext;
use dagnet_auth::credentials::models::AuthenticatedPerson;
use dagnet_server::api::{
    main::identity::configure::configure,
    models::{ApiAuthentication, BrowserNames, HumanLogin, LoginPage},
};
use dagnet_store::store::{
    main::{begin::begin, commit::commit, query::query},
    models::{ControlStore, Parameter, TransactionMode},
};
use serde_json::{Value, json};
use std::net::SocketAddr;
use tower::ServiceExt;
use utoipa::OpenApi;
use uuid::Uuid;
pub(crate) const ORIGIN: &str = "http://control.example.com";
pub(crate) const PUBLIC_HOST: &str = "control.example.com";
pub(crate) const USER_HEADER: &str = "x-example-user";
pub(crate) const PAGE: LoginPage = LoginPage {
    product: "SQLBuild",
    command: "sqb",
    browser: BrowserNames {
        session_cookie: "__Host-sqb-session",
        csrf_cookie: "__Host-sqb-csrf",
        csrf_header: "x-sqb-csrf",
        key_prefix: "sqbk_",
    },
    return_cookie: "__Host-sqb-cli-return",
    flow_cookie: "__Host-sqb-oidc",
    username_header: "x-sqb-user",
    principal_prefix: b"sqlbuild:trusted-proxy-principal:",
};
pub(crate) fn proxy_login(allowed_hosts: &[&str]) -> HumanLogin {
    HumanLogin::TrustedProxy(
        serde_json::from_value(json!({
            "origin": ORIGIN,
            "username_header": USER_HEADER,
            "allowed_hosts": allowed_hosts,
        }))
        .expect("proxy settings with the default peers"),
    )
}

pub(crate) async fn application(
    store: &ControlStore,
    authentication: ApiAuthentication,
    address: SocketAddr,
) -> Router {
    let person =
        dagnet_api::api::main::access_routes::access_routes::<Action>(PAGE.browser.key_prefix)
            .route(
                "/api/control/bootstrap",
                get(
                    |Extension(person): Extension<AuthenticatedPerson>| async move {
                        person.0.to_string()
                    },
                ),
            )
            .route("/api/control/runs", post(crate::proxy::runs::request));
    let person = person.route(
        "/api/control/locations/{location_id}/targets/{target}/runs",
        get(crate::proxy::runs::list),
    );
    let (scope, routes, groups) = configure::<crate::actions::Action, ()>(
        (person, Default::default(), PAGE),
        store,
        (authentication, Default::default()),
        address,
    )
    .await
    .expect("sign-in routes");
    dagnet_server::api::main::identity::publish_group_roles::publish_group_roles(store, &groups)
        .await
        .expect("publish configured groups");
    dagnet_server::process::main::application::application(
        routes
            .merge(crate::proxy::machine::routes(store))
            .with_state(store.clone())
            .layer(Extension(())),
        (scope, address),
        (
            dagnet_server::health::models::ServerHealth::new("test", false),
            str::to_owned,
        ),
        (&[], dagnet_server::api::models::LoginContract::openapi),
    )
}
/// Sends `request` through the sign-in routes `login` configures, as if it arrived from `peer`.
pub(crate) async fn send_from_peer(
    store: &ControlStore,
    login: HumanLogin,
    (peer, mut request): (&str, axum::http::Request<axum::body::Body>),
) -> axum::response::Response {
    let routes = application(
        store,
        ApiAuthentication {
            login,
            ..ApiAuthentication::default()
        },
        "127.0.0.1:8080".parse().expect("listener"),
    )
    .await;
    let peer = std::net::SocketAddr::new(peer.parse().expect("peer IP"), 40_000);
    request.extensions_mut().insert(ConnectInfo(peer));
    routes.oneshot(request).await.expect("response")
}

pub(crate) async fn rows(store: &ControlStore, sql: &str, parameters: Vec<Parameter>) -> Value {
    let (transaction, rows) = query(
        begin(store, TransactionMode::Read).await.expect("read"),
        sql,
        parameters,
    )
    .await
    .expect("query");
    commit(transaction).await.expect("read complete");
    json!(rows)
}
pub(crate) fn owner() -> AuditContext {
    AuditContext {
        actor: "local-control-store-owner".into(),
        granting_role: "control-store-owner".into(),
        request_id: Uuid::now_v7(),
        ip_address: None,
    }
}

/// A service account `name` with `role`, made by the owner, and its key.
pub(crate) async fn service_account(
    store: &ControlStore,
    name: &str,
    role: BuiltinRole,
) -> IssuedServiceKey {
    let request = NewServiceAccount {
        name: name.into(),
        description: None,
        role,
    };
    create_service_account::<Action>(
        store,
        (&owner(), ServiceAccountAuthority::Owner),
        (&request, None),
        PAGE.browser.key_prefix,
    )
    .await
    .expect("service account")
}

pub(crate) fn bootstrap(
    host: &str,
    user: Option<&str>,
    authorization: Option<(&str, &str)>,
) -> axum::extract::Request {
    let request = axum::http::Request::get("/api/control/bootstrap").header("host", host);
    let request = user
        .into_iter()
        .fold(request, |r, user| r.header("x-sqb-user", user));
    authorization
        .into_iter()
        .fold(request, |r, (scheme, key)| {
            r.header("authorization", format!("{scheme} {key}"))
        })
        .body(axum::body::Body::empty())
        .expect("request")
}

pub(crate) async fn start_api_with_authentication(
    store: &ControlStore,
    authentication: ApiAuthentication,
) -> TestApi {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
        .await
        .expect("isolated API socket");
    let address = listener.local_addr().expect("API address");
    let routes = application(store, authentication, address).await;
    let (shutdown, signal) = tokio::sync::oneshot::channel();
    let task = tokio::spawn(async move {
        axum::serve(
            listener,
            routes.into_make_service_with_connect_info::<SocketAddr>(),
        )
        .with_graceful_shutdown(async {
            let _ = signal.await;
        })
        .await
    });
    TestApi {
        url: format!("http://{address}"),
        shutdown,
        task,
    }
}
pub(crate) async fn stop_api(api: TestApi) {
    api.shutdown.send(()).expect("request API shutdown");
    tokio::time::timeout(std::time::Duration::from_secs(2), api.task)
        .await
        .expect("prompt API shutdown")
        .expect("join API server")
        .expect("API server stopped cleanly");
}
