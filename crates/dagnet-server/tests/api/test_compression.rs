//! Compression eligibility in the production middleware, independent of host handlers.
use crate::api::tests::{helpers::run, test_types::CompressionTestCase};
use crate::health::models::ServerHealth;
use crate::process::main::application::application;
use axum::{
    Router,
    body::Body,
    http::{Request, StatusCode, header},
    routing::{get, post},
};
use tower::ServiceExt;
use utoipa::OpenApi;
#[test]
fn given_large_responses_when_requesting_then_only_people_reads_are_compressed() {
    let test_cases = [
        CompressionTestCase {
            description: "a person's read",
            method: reqwest::Method::GET,
            path: "/api/control/locations/{location}/targets/development/nodes",
            accept_encoding: "gzip",
            expected_status: 200,
            expected_gzip: true,
        },
        CompressionTestCase {
            description: "a client that does not accept gzip",
            method: reqwest::Method::GET,
            path: "/api/control/locations/{location}/targets/development/nodes",
            accept_encoding: "identity",
            expected_status: 200,
            expected_gzip: false,
        },
        CompressionTestCase {
            description: "the sign-in session, which carries the CSRF token",
            method: reqwest::Method::GET,
            path: "/api/auth/session",
            accept_encoding: "gzip",
            expected_status: 200,
            expected_gzip: false,
        },
        CompressionTestCase {
            description: "the change feed, whose events must not wait in an encoder",
            method: reqwest::Method::GET,
            path: "/api/control/locations/{location}/targets/development/changes",
            accept_encoding: "gzip",
            expected_status: 200,
            expected_gzip: false,
        },
        CompressionTestCase {
            description: "a write",
            method: reqwest::Method::POST,
            path: "/api/control/locations/{location}/targets/development/plans",
            accept_encoding: "gzip",
            expected_status: 401,
            expected_gzip: false,
        },
        CompressionTestCase {
            description: "the location API",
            method: reqwest::Method::GET,
            path: "/api/locations/{location}/targets/development/metadata/watermark",
            accept_encoding: "gzip",
            expected_status: 401,
            expected_gzip: false,
        },
    ];
    run(async {
        let read = || async { "orders".repeat(256) };
        let refused = || async { (StatusCode::UNAUTHORIZED, "refused".repeat(256)) };
        let routes = Router::new()
            .route(
                "/api/control/locations/{location}/targets/development/nodes",
                get(read),
            )
            .route("/api/auth/session", get(read))
            .route(
                "/api/control/locations/{location}/targets/development/changes",
                get(|| async {
                    (
                        [(header::CONTENT_TYPE, "text/event-stream")],
                        "data: update\n\n".repeat(128),
                    )
                }),
            )
            .route(
                "/api/control/locations/{location}/targets/development/plans",
                post(refused),
            )
            .route(
                "/api/locations/{location}/targets/development/metadata/watermark",
                get(refused),
            );
        let app = application(
            routes,
            (None, "127.0.0.1:8000".parse().expect("address")),
            (ServerHealth::new("test", false), str::to_owned),
            (&[], crate::api::models::LoginContract::openapi),
        );
        let location = uuid::Uuid::now_v7().to_string();
        for test_case in test_cases {
            let request = Request::builder()
                .method(test_case.method)
                .uri(test_case.path.replace("{location}", &location))
                .header(header::ACCEPT_ENCODING, test_case.accept_encoding)
                .body(Body::empty())
                .expect("request");
            let response = app.clone().oneshot(request).await.expect("response");
            let encoding = response.headers().get(header::CONTENT_ENCODING).cloned();
            assert_eq!(
                (
                    response.status().as_u16(),
                    encoding.as_ref().is_some_and(|value| value == "gzip")
                ),
                (test_case.expected_status, test_case.expected_gzip),
                "{}: content-encoding {encoding:?}",
                test_case.description
            );
        }
    });
}
