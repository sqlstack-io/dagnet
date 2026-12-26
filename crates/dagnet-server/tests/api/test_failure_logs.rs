//! A failed or refused read of a run leaves one log line naming the run, the request, the status and why, and its reply names the request and the run, so a person can quote it; an expired session or a missing item elsewhere stays quiet.

use axum::extract::{Path, Query};
use axum::http::StatusCode;
use axum::routing::get;
use axum::{Router, middleware};
use uuid::Uuid;

use crate::api::_helpers::transport::error_reply::failure_line;
use crate::api::main::transport::identify_request::identify_request;
use crate::api::main::transport::not_found::not_found;
use crate::api::tests::helpers::{run, unchanged};
use crate::api::tests::test_types::{FailedRunReadTestCase, FailureLineTestCase};
use crate::health::models::ServerHealth;
use dagnet_api::api::errors::ApiError;
use dagnet_api::api::models::ApiErrorBody;
use dagnet_api::tls::main::client_builder::client_builder;

const RUN: &str = "0190f2d4-5c6a-7b8c-9d0e-1f2a3b4c5d6e";
const REQUEST: &str = "0190f2d4-0000-7000-8000-000000000001";

#[test]
fn given_a_failed_or_refused_request_when_logged_then_a_run_read_names_its_run_request_status_and_reason()
 {
    let test_cases = [
        FailureLineTestCase {
            description: "a run's follow read the server can't find",
            status: 404,
            read: "GET /api/control/locations/0190f2d4-5c6a-7b8c-9d0e-1f2a3b4c5d00/targets/prod/runs/{run}/follow",
            expected_line: Some(
                "Refused GET /api/control/locations/0190f2d4-5c6a-7b8c-9d0e-1f2a3b4c5d00/targets/prod/runs/{run}/follow with HTTP 404 (request {request}, run {run}): run not found",
            ),
        },
        FailureLineTestCase {
            description: "a run's follow read refused for an expired session",
            status: 401,
            read: "GET /api/control/locations/0190f2d4-5c6a-7b8c-9d0e-1f2a3b4c5d00/targets/prod/runs/{run}/follow",
            expected_line: Some(
                "Refused GET /api/control/locations/0190f2d4-5c6a-7b8c-9d0e-1f2a3b4c5d00/targets/prod/runs/{run}/follow with HTTP 401 (request {request}, run {run}): run not found",
            ),
        },
        FailureLineTestCase {
            description: "a run's follow read that failed without a database cause",
            status: 500,
            read: "GET /api/control/locations/0190f2d4-5c6a-7b8c-9d0e-1f2a3b4c5d00/targets/prod/runs/{run}/follow",
            expected_line: Some(
                "Failed GET /api/control/locations/0190f2d4-5c6a-7b8c-9d0e-1f2a3b4c5d00/targets/prod/runs/{run}/follow with HTTP 500 (request {request}, run {run}): run not found",
            ),
        },
        FailureLineTestCase {
            description: "a failure of a read that addresses no run",
            status: 500,
            read: "GET /api/control/locations/0190f2d4-5c6a-7b8c-9d0e-1f2a3b4c5d00/targets/prod/jobs",
            expected_line: Some(
                "Failed GET /api/control/locations/0190f2d4-5c6a-7b8c-9d0e-1f2a3b4c5d00/targets/prod/jobs with HTTP 500 (request {request}): run not found",
            ),
        },
        FailureLineTestCase {
            description: "an expired session on a read that addresses no run",
            status: 401,
            read: "GET /api/control/locations/0190f2d4-5c6a-7b8c-9d0e-1f2a3b4c5d00/targets/prod/jobs",
            expected_line: None,
        },
        FailureLineTestCase {
            description: "a missing job",
            status: 404,
            read: "GET /api/control/locations/0190f2d4-5c6a-7b8c-9d0e-1f2a3b4c5d00/targets/prod/jobs/orders",
            expected_line: None,
        },
        FailureLineTestCase {
            description: "a path whose run segment is not a run ID",
            status: 404,
            read: "GET /api/control/locations/0190f2d4-5c6a-7b8c-9d0e-1f2a3b4c5d00/targets/prod/runs/latest",
            expected_line: None,
        },
        FailureLineTestCase {
            description: "a refusal of a request elsewhere keeps its log line",
            status: 409,
            read: "POST /api/control/runs",
            expected_line: Some(
                "Refused POST /api/control/runs with HTTP 409 (request {request}): run not found",
            ),
        },
    ];
    for test_case in test_cases {
        let request = Uuid::parse_str(REQUEST).expect("request ID");
        let run = Uuid::parse_str(RUN).expect("run ID");
        let read = test_case.read.replace("{run}", RUN);
        let addressed = read.contains(RUN).then_some(run);
        let body = ApiErrorBody {
            error: "run not found".into(),
            code: None,
            field: None,
            run_id: None,
            decision_id: None,
            request_id: None,
            cause: None,
        };
        let line = failure_line(
            StatusCode::from_u16(test_case.status).expect("status"),
            (request, &read, addressed),
            (&body, unchanged),
        );
        assert_eq!(
            line,
            test_case
                .expected_line
                .map(|line| line.replace("{run}", RUN).replace("{request}", REQUEST)),
            "{}",
            test_case.description
        );
    }
}

#[test]
fn given_a_failed_follow_read_when_answered_then_its_reply_names_its_request_and_run() {
    let test_cases = [
        FailedRunReadTestCase {
            description: "a run the server can't find yet",
            status: 404,
            expected_named: true,
        },
        FailedRunReadTestCase {
            description: "a read that failed",
            status: 500,
            expected_named: true,
        },
    ];
    run(async {
        let application = Router::new()
            .route(
                "/api/control/locations/{location_id}/targets/{target}/runs/{run_id}/follow",
                get(
                    |Path(_): Path<(Uuid, String, Uuid)>,
                     Query(answer): Query<std::collections::HashMap<String, u16>>| async move {
                        let mut error: ApiError = not_found("run not found");
                        error.status = StatusCode::from_u16(answer["status"]).expect("status");
                        Err::<(), ApiError>(error)
                    },
                ),
            )
            .layer(middleware::from_fn_with_state(
                (ServerHealth::new("test", false), unchanged as crate::api::types::RedactText),
                identify_request,
            ));
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
            .await
            .expect("socket");
        let url = format!("http://{}", listener.local_addr().expect("address"));
        let server = tokio::spawn(async move { axum::serve(listener, application).await });
        let client = client_builder().build().expect("HTTP client");
        for test_case in test_cases {
            let response = client
                .get(format!(
                    "{url}/api/control/locations/0190f2d4-5c6a-7b8c-9d0e-1f2a3b4c5d00/targets/prod/runs/{RUN}/follow?status={}",
                    test_case.status
                ))
                .send()
                .await
                .expect("request");
            let header = response
                .headers()
                .get("x-request-id")
                .and_then(|value| value.to_str().ok())
                .map(str::to_owned);
            let status = response.status().as_u16();
            let body: serde_json::Value = response.json().await.expect("body");
            let named = header.is_some()
                && body["request_id"].as_str() == header.as_deref()
                && body["run_id"].as_str() == Some(RUN);
            assert_eq!(
                (status, named),
                (test_case.status, test_case.expected_named),
                "{}: {body}",
                test_case.description
            );
        }
        server.abort();
    });
}
