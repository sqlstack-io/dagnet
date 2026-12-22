use crate::proxy::helpers::{PUBLIC_HOST, send_from_peer, service_account};
use crate::proxy::test_types::{HttpLoginTestCase, LoginModeTestCase, ProxyBindingTestCase};
use crate::store_helpers::{close_test_store, migrate_store, open_test_store, run};
use crate::store_test_types::Backend;
use axum::{
    body::Body,
    http::{StatusCode, header::HOST},
};
use dagnet_auth::access::models::BuiltinRole;
use dagnet_server::api::models::{HumanLogin, TrustedProxyAuthentication, UnknownProxyUsers};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

#[test]
fn given_an_http_proxy_when_a_cli_starts_login_then_only_the_server_can_opt_in() {
    use crate::proxy::helpers::{ORIGIN, application, proxy_login};
    use axum::{Extension, extract::ConnectInfo};
    use dagnet_server::api::models::{ApiAuthentication, CliLoginPolicy};
    use tower::ServiceExt;
    let test_cases = [
        HttpLoginTestCase {
            description: "no server opt-in",
            enabled: false,
            expected_status: StatusCode::UNAUTHORIZED,
        },
        HttpLoginTestCase {
            description: "server enabled HTTP",
            enabled: true,
            expected_status: StatusCode::OK,
        },
    ];
    for test_case in test_cases {
        run(async {
            let fixture = open_test_store(Backend::Sqlite).await.expect("SQLite");
            migrate_store(&fixture.store).await.expect("migrate");
            let peer = "127.0.0.1:8080".parse().expect("listener");
            let routes = application(
                &fixture.store,
                ApiAuthentication {
                    login: proxy_login(&[PUBLIC_HOST]),
                    ..Default::default()
                },
                peer,
            )
            .await;
            let routes = routes.layer(Extension(CliLoginPolicy {
                allow_http_login: test_case.enabled,
                ..Default::default()
            }));
            let request = axum::http::Request::post("/api/auth/cli/start")
                .header(HOST, PUBLIC_HOST)
                .header("origin", ORIGIN)
                .header("content-type", "application/json")
                .header("dagnet-http-login", "allowed")
                .extension(ConnectInfo(peer))
                .body(Body::from(
                    serde_json::json!({"client_hash":"a".repeat(64)}).to_string(),
                ))
                .expect("request");
            let response = routes.oneshot(request).await.expect("response");
            assert_eq!(
                response.status(),
                test_case.expected_status,
                "{}",
                test_case.description
            );
            assert_eq!(
                response.headers().contains_key("dagnet-http-login"),
                test_case.enabled
            );
            close_test_store(fixture).await;
        });
    }
}

#[test]
fn given_a_proxy_binding_to_a_service_account_when_the_proxy_names_it_then_it_never_signs_in() {
    let test_cases = [ProxyBindingTestCase {
        description: "a trusted proxy names a username bound to a service account",
        expected_status: StatusCode::UNAUTHORIZED,
    }];
    for test_case in test_cases {
        run(async {
            let Some(fixture) = open_test_store(Backend::Sqlite).await else {
                return;
            };
            let store = &fixture.store;
            migrate_store(store).await.expect("migrate");
            let deploy = service_account(store, "orders-deploy", BuiltinRole::Developer).await;
            let login = HumanLogin::TrustedProxy(TrustedProxyAuthentication {
                allowed_hosts: Vec::new(),
                origin: "https://control.example.com".into(),
                trusted_peers: BTreeSet::from(["::ffff:127.0.0.1".parse().expect("peer")]),
                identities: BTreeMap::from([("deploy".into(), deploy.account.principal_id)]),
                username_header: Some("X-SQB-User".into()),
                display_name_header: None,
                email_header: None,
                unknown_users: UnknownProxyUsers::Reject,
                proxy_logout_url: None,
            });
            let request = axum::http::Request::get("/api/control/bootstrap")
                .header(HOST, PUBLIC_HOST)
                .header("x-sqb-user", "deploy")
                .body(Body::empty())
                .expect("request");
            let response = send_from_peer(store, login, ("127.0.0.1", request)).await;
            assert_eq!(
                response.status(),
                test_case.expected_status,
                "{}",
                test_case.description
            );

            close_test_store(fixture).await;
        });
    }
}

#[test]
fn given_a_server_without_sign_in_when_asked_how_people_sign_in_then_it_answers_keys_only() {
    let test_cases = [
        LoginModeTestCase {
            description: "a server without sign-in for people",
            login: || HumanLogin::None,
            expected_status: StatusCode::OK,
            expected_mode: "keys",
        },
        LoginModeTestCase {
            description: "a server with password sign-in",
            login: || HumanLogin::Password("https://control.example.com".into()),
            expected_status: StatusCode::NOT_FOUND,
            expected_mode: "",
        },
    ];
    for test_case in test_cases {
        run(async {
            let Some(fixture) = open_test_store(Backend::Sqlite).await else {
                return;
            };
            let store = &fixture.store;
            migrate_store(store).await.expect("migrate");
            let request = axum::http::Request::get("/api/auth/login-mode")
                .header(HOST, PUBLIC_HOST)
                .body(Body::empty())
                .expect("request");
            let response = send_from_peer(store, (test_case.login)(), ("127.0.0.1", request)).await;
            let status = response.status();
            let bytes = axum::body::to_bytes(response.into_body(), 4096)
                .await
                .expect("login mode");
            let body: Value = serde_json::from_slice(&bytes).unwrap_or(Value::Null);
            assert_eq!(
                (status, body["login_mode"].as_str().unwrap_or_default()),
                (test_case.expected_status, test_case.expected_mode),
                "{}",
                test_case.description
            );

            close_test_store(fixture).await;
        });
    }
}
