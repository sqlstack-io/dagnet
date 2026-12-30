//! Open just the configured routes. A credential must never fall back to anonymous access.
use crate::proxy::{
    helpers::{ORIGIN, PAGE, PUBLIC_HOST, USER_HEADER, proxy_login},
    test_types::AnonymousTestCase,
};
use crate::{
    actions::Action,
    store_helpers::{close_test_store, migrate_store, open_test_store, run},
    store_test_types::Backend,
};
use axum::{
    Extension, Router,
    body::Body,
    extract::ConnectInfo,
    http::{Request, StatusCode},
    routing::any,
};
use dagnet_auth::credentials::models::{AuditContext, AuthenticatedPerson};
use dagnet_server::api::{
    main::identity::configure::configure,
    models::{
        AnonymousRepublish, AnonymousRepublisher, AnonymousRunReads, ApiAuthentication, DefaultRole,
    },
};
use std::net::SocketAddr;
use tower::ServiceExt;
use uuid::Uuid;

#[test]
fn given_anonymous_openings_when_callers_supply_scope_and_credentials_then_only_configured_routes_open()
 {
    let test_cases = [
        AnonymousTestCase {
            description: "open by exception",
            allowed: false,
            evidence: false,
            expected_default: StatusCode::UNAUTHORIZED,
            expected_output: StatusCode::UNAUTHORIZED,
        },
        AnonymousTestCase {
            description: "closed by exception",
            allowed: true,
            evidence: true,
            expected_default: StatusCode::ACCEPTED,
            expected_output: StatusCode::OK,
        },
    ];
    for test_case in test_cases {
        run(async {
            let fixture = open_test_store(Backend::Sqlite).await.expect("database");
            let store = &fixture.store;
            migrate_store(store).await.expect("schema");
            let (open, closed) = (Uuid::now_v7(), Uuid::now_v7());
            let republish = AnonymousRepublish {
                allowed: test_case.allowed,
                locations: [(open, true), (closed, false)].into(),
            };
            let reads = AnonymousRunReads {
                enabled: true,
                evidence: test_case.evidence,
            };
            let path = "/api/control/locations/{location}/targets/{target}/{*rest}";
            let signed = Router::new().route(
                path,
                any(|Extension(_): Extension<AuthenticatedPerson>| async { StatusCode::CREATED }),
            );
            let writes = Router::new().route(
                path,
                any(
                    |Extension(_): Extension<AnonymousRepublisher>,
                     Extension(context): Extension<AuditContext>| async move {
                        assert_eq!(context.granting_role, "anonymous-republish");
                        StatusCode::ACCEPTED
                    },
                ),
            );
            let views = Router::new().route(
                path,
                any(
                    move |Extension(role): Extension<DefaultRole>,
                          Extension(person): Extension<AuthenticatedPerson>| async move {
                        assert_eq!(
                            person.0,
                            dagnet_auth::credentials::constants::ANONYMOUS_PRINCIPAL
                        );
                        assert_eq!(
                            role,
                            DefaultRole::AnonymousRunReader {
                                evidence: test_case.evidence
                            }
                        );
                        StatusCode::OK
                    },
                ),
            );
            let address: SocketAddr = "127.0.0.1:8080".parse().expect("address");
            let (_, routes, _) = configure::<Action, ()>(
                (signed, (writes, views), PAGE),
                store,
                (
                    ApiAuthentication {
                        login: proxy_login(&[PUBLIC_HOST]),
                        ..Default::default()
                    },
                    (republish, reads),
                ),
                address,
            )
            .await
            .expect("configure");
            let routes = routes
                .with_state(store.clone())
                .layer(Extension(()))
                .layer(Extension(ConnectInfo(address)));
            let send =
                async |method: &str,
                       location: Uuid,
                       rest: &str,
                       (host, origin, extra): (&str, &str, (&str, &str))| {
                    let request = Request::builder()
                        .method(method)
                        .uri(format!(
                            "/api/control/locations/{location}/targets/dev/{rest}"
                        ))
                        .header("host", host)
                        .header("origin", origin)
                        .header(extra.0, extra.1)
                        .body(Body::empty())
                        .expect("request");
                    routes.clone().oneshot(request).await.expect("response")
                };
            let neutral = ("accept", "application/json");
            let local = (PUBLIC_HOST, ORIGIN, neutral);
            for (method, rest, expected) in [
                ("POST", "republish", StatusCode::ACCEPTED),
                ("GET", "republish/id", StatusCode::ACCEPTED),
                ("GET", "discovered", StatusCode::ACCEPTED),
                ("GET", "runs", StatusCode::OK),
                ("GET", "runs/page", StatusCode::OK),
                ("POST", "runs/page", StatusCode::UNAUTHORIZED),
                ("GET", "runs/id/nodes", StatusCode::OK),
                ("GET", "runs/id/family", StatusCode::OK),
                ("GET", "runs/id/root-failures", StatusCode::OK),
                ("GET", "runs/id/output/lines", test_case.expected_output),
                (
                    "GET",
                    "runs/id/nodes/orders/error",
                    test_case.expected_output,
                ),
                ("POST", "runs", StatusCode::UNAUTHORIZED),
                ("GET", "runs/id/cancel", StatusCode::UNAUTHORIZED),
            ] {
                let response = send(method, open, rest, local).await;
                assert_eq!(
                    response.status(),
                    expected,
                    "{}: {rest}",
                    test_case.description
                );
                assert_eq!(response.headers()["cache-control"], "no-store");
            }
            assert_eq!(
                send("POST", closed, "republish", local).await.status(),
                StatusCode::UNAUTHORIZED
            );
            assert_eq!(
                send("POST", Uuid::now_v7(), "republish", local)
                    .await
                    .status(),
                test_case.expected_default
            );
            for (method, rest) in [("POST", "republish"), ("GET", "runs"), ("GET", "runs/page")] {
                for extra in [
                    ("authorization", "Session invalid"),
                    ("cookie", "invalid=1"),
                    ("authorization", "Bearer invalid"),
                ] {
                    assert!(
                        send(method, open, rest, (PUBLIC_HOST, ORIGIN, extra))
                            .await
                            .status()
                            .is_client_error()
                    );
                }
                for headers in [
                    ("other.example.com", ORIGIN, neutral),
                    (PUBLIC_HOST, "https://other.example.com", neutral),
                ] {
                    assert!(
                        send(method, open, rest, headers)
                            .await
                            .status()
                            .is_client_error()
                    );
                }
                assert_eq!(
                    send(
                        method,
                        open,
                        rest,
                        (PUBLIC_HOST, ORIGIN, (USER_HEADER, "orders"))
                    )
                    .await
                    .status(),
                    StatusCode::CREATED
                );
            }
            let (_, disabled, _) = configure::<Action, ()>(
                (
                    Router::new().route(path, any(|| async { StatusCode::CREATED })),
                    (
                        Router::new(),
                        Router::new().route(path, any(|| async { StatusCode::OK })),
                    ),
                    PAGE,
                ),
                store,
                (
                    ApiAuthentication {
                        login: proxy_login(&[PUBLIC_HOST]),
                        ..Default::default()
                    },
                    Default::default(),
                ),
                address,
            )
            .await
            .expect("configure closed");
            let request = Request::get(format!(
                "/api/control/locations/{open}/targets/dev/runs/page"
            ))
            .header("host", PUBLIC_HOST)
            .header("origin", ORIGIN)
            .extension(ConnectInfo(address))
            .body(Body::empty())
            .expect("request");
            assert_eq!(
                disabled
                    .with_state(store.clone())
                    .layer(Extension(()))
                    .oneshot(request)
                    .await
                    .expect("response")
                    .status(),
                StatusCode::UNAUTHORIZED
            );
            close_test_store(fixture).await;
        });
    }
}
