use crate::store_helpers::run;
use crate::test_types::ClientTestCase;
use axum::{
    Json, Router,
    http::{HeaderMap, StatusCode},
    response::Redirect,
    routing::get,
};
use dagnet_api::api::{
    errors::ClientError,
    main::{client_response::client_response, connect_client::connect_client},
    models::{ApiErrorCode, ClientRelease},
};
use serde_json::{Value, json};

#[test]
fn given_a_credentialed_task_process_when_the_server_redirects_then_the_redirect_is_not_followed() {
    let test_cases = [
        ClientTestCase {
            description: "redirect",
            path: "redirect",
            expected_status: StatusCode::TEMPORARY_REDIRECT,
        },
        ClientTestCase {
            description: "old server",
            path: "old",
            expected_status: StatusCode::UNPROCESSABLE_ENTITY,
        },
        ClientTestCase {
            description: "private diagnostics",
            path: "failed",
            expected_status: StatusCode::INTERNAL_SERVER_ERROR,
        },
    ];
    run(async {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
            .await
            .expect("listener");
        let url = format!("http://{}/api", listener.local_addr().expect("address"));
        let routes=Router::new()
.route("/api/redirect",get(||async{Redirect::temporary("/other")}))
.route("/api/old",get(||async{(StatusCode::UNPROCESSABLE_ENTITY,"invalid change")}))
.route("/api/failed",get(||async{(StatusCode::INTERNAL_SERVER_ERROR,Json(json!({"error":"private"})))}))
.route("/api/refusal",get(|headers:HeaderMap|async move{
assert_eq!(headers["authorization"],"Bearer example");
assert_eq!(headers["x-dagnet-version"],"1");
(StatusCode::UNPROCESSABLE_ENTITY,Json(json!({"error":"bad value","code":"wrong_shape","field":"change.reason"})))
}));
        let server = tokio::spawn(async move {
            axum::serve(listener, routes).await.expect("serve");
        });
        let connection = connect_client(
            &url,
            "example",
            ClientRelease {
                header: "x-dagnet-version",
                version: Some("1"),
            },
        )
        .expect("connection");
        let request = |path: &str| {
            connection
                .client
                .get(connection.endpoint(&[path]).expect("endpoint"))
        };
        for test_case in test_cases {
            let Err(ClientError::Rejected(status)) =
                client_response::<Value>(request(test_case.path)).await
            else {
                panic!("{}", test_case.description)
            };
            assert_eq!(
                status, test_case.expected_status,
                "{}",
                test_case.description
            );
        }
        let Err(ClientError::Refused {
            code,
            field,
            reason,
            ..
        }) = client_response::<Value>(request("refusal")).await
        else {
            panic!("expected structured refusal")
        };
        assert_eq!(
            (code, field.as_deref(), reason.as_str()),
            (
                Some(ApiErrorCode::WrongShape),
                Some("change.reason"),
                "bad value"
            )
        );
        server.abort();
    });
}
