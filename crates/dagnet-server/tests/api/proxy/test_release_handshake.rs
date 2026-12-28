//! A mismatched location or task process is refused before it can take work. Only location refusals enter the location audit.
use crate::proxy::{
    claims::claim_run,
    helpers::{owner, rows, start_api_with_authentication, stop_api},
    machine::{check_in, queue},
    test_types::ReleaseHandshakeTestCase,
};
use crate::{
    location_helpers::create_location,
    store_helpers::{close_test_store, migrate_store, open_test_store, run},
    store_test_types::Backend,
};
use chrono::{Duration, Utc};
use dagnet_api::tls::main::client_builder::client_builder;
use dagnet_auth::credentials::{main::tokens::issue_token::issue_token, models::CredentialScope};
use dagnet_server::platform::models::{LocationWorkPoll, LocationWorkScope};
use dagnet_store::store::models::Parameter;
use serde_json::Value;
use uuid::Uuid;
/// The release unit tests run as, on both sides.
const SERVER_RELEASE: &str = "0.0.0-test";

#[test]
fn given_a_location_and_a_task_process_when_they_name_another_release_or_none_then_the_server_refuses_them_before_any_work_is_claimed_and_audits_location_refusals()
 {
    let older = "this location runs SQLBuild 0.330.0 and the server runs SQLBuild 0.0.0-test; run the same SQLBuild version on both";
    let unnamed = "this location runs an older SQLBuild that doesn't name its version and the server runs SQLBuild 0.0.0-test; run the same SQLBuild version on both";
    let test_cases = [
        ReleaseHandshakeTestCase {
            description: "SQLite: the server's own release claims the work",
            backend: Backend::Sqlite,
            sent: Some(SERVER_RELEASE),
            expected_poll: (200, None, None, true),
            expected_task_process_status: 200,
            expected_refusal_recorded: false,
        },
        ReleaseHandshakeTestCase {
            description: "SQLite: an older release is refused and claims nothing",
            backend: Backend::Sqlite,
            sent: Some("0.330.0"),
            expected_poll: (409, Some("release_mismatch"), Some(older), false),
            expected_task_process_status: 409,
            expected_refusal_recorded: true,
        },
        ReleaseHandshakeTestCase {
            description: "SQLite: a release that names no version is refused and claims nothing",
            backend: Backend::Sqlite,
            sent: None,
            expected_poll: (409, Some("release_mismatch"), Some(unnamed), false),
            expected_task_process_status: 409,
            expected_refusal_recorded: true,
        },
        ReleaseHandshakeTestCase {
            description: "PostgreSQL: the server's own release claims the work",
            backend: Backend::Postgres,
            sent: Some(SERVER_RELEASE),
            expected_poll: (200, None, None, true),
            expected_task_process_status: 200,
            expected_refusal_recorded: false,
        },
        ReleaseHandshakeTestCase {
            description: "PostgreSQL: an older release is refused and claims nothing",
            backend: Backend::Postgres,
            sent: Some("0.330.0"),
            expected_poll: (409, Some("release_mismatch"), Some(older), false),
            expected_task_process_status: 409,
            expected_refusal_recorded: true,
        },
    ];

    for test_case in test_cases {
        run(async {
            let Some(fixture) = open_test_store(test_case.backend).await else {
                return;
            };
            let store = &fixture.store;
            migrate_store(store).await.expect("migrate");
            let location_id = create_location(store, "orders", "test-admin")
                .await
                .expect("location");
            let (run_id, claim_id) = (Uuid::now_v7(), Uuid::now_v7());
            claim_run(store, location_id, (run_id, claim_id)).await;
            let session_id = Uuid::now_v7();
            let request_id = Uuid::now_v7();
            queue(store, location_id, session_id, request_id).await;
            let audit = owner();
            let expires = Utc::now() + Duration::hours(1);
            let location = CredentialScope::Location { location_id };
            let location_token = issue_token(store, &audit, location, expires)
                .await
                .expect("location token");

            let task_process = CredentialScope::Run { run_id, claim_id };
            let task_process_token = issue_token(store, &audit, task_process, expires)
                .await
                .expect("task process token");
            let api = start_api_with_authentication(store, Default::default()).await;
            let client = client_builder().build().expect("HTTP client");
            let named: reqwest::header::HeaderMap = test_case
                .sent
                .iter()
                .map(|release| {
                    (
                        reqwest::header::HeaderName::from_static("x-sqlbuild-version"),
                        reqwest::header::HeaderValue::from_static(release),
                    )
                })
                .collect();
            let poll = LocationWorkPoll {
                session_id,
                target: "orders".into(),
                scope: LocationWorkScope::All,
                held: Vec::new(),
            };
            let polled = client
                .post(format!("{}/api/locations/{location_id}/work/poll", api.url))
                .bearer_auth(&location_token.bearer)
                .headers(named.clone())
                .json(&poll)
                .send()
                .await
                .expect("poll");
            let status = polled.status().as_u16();
            let body: Value = polled.json().await.unwrap_or(Value::Null);
            let task_process_status = client
                .get(format!("{}/api/runs/{run_id}/execution", api.url))
                .bearer_auth(&task_process_token.bearer)
                .headers(named.clone())
                .send()
                .await
                .expect("execution")
                .status()
                .as_u16();
            let claimed = rows(
                store,
                "SELECT claim_id FROM dgn_location_work WHERE request_id=$1",
                vec![Parameter::Id(request_id)],
            )
            .await;
            let refusal = |key: &str| body.get(key).and_then(Value::as_str).map(str::to_owned);
            let recorded=rows(store,"SELECT after_json ->> 'reason' AS reason FROM dgn_security_audit WHERE action='location.release_refused' AND scope_json ->> 'location_id'=$1",vec![Parameter::Text(location_id.to_string())]).await;
            let reason = recorded[0]["reason"].as_str().map(str::to_owned);
            check_in(store, session_id).await;
            client
                .post(format!("{}/api/locations/{location_id}/work/poll", api.url))
                .bearer_auth(&location_token.bearer)
                .headers(named)
                .json(&poll)
                .send()
                .await
                .expect("poll again after another check-in");
            let audited = rows(
                store,
                "SELECT event_id FROM dgn_security_audit WHERE action='location.release_refused'",
                vec![],
            )
            .await
            .as_array()
            .expect("audit rows")
            .len();
            assert_eq!(
                (
                    (
                        status,
                        refusal("code"),
                        refusal("error"),
                        !claimed[0]["claim_id"].is_null()
                    ),
                    task_process_status,
                    reason,
                    audited
                ),
                (
                    (
                        test_case.expected_poll.0,
                        test_case.expected_poll.1.map(str::to_owned),
                        test_case.expected_poll.2.map(str::to_owned),
                        test_case.expected_poll.3
                    ),
                    test_case.expected_task_process_status,
                    test_case.expected_poll.2.map(str::to_owned),
                    usize::from(test_case.expected_refusal_recorded)
                ),
                "{}",
                test_case.description
            );

            stop_api(api).await;
            close_test_store(fixture).await;
        });
    }
}
