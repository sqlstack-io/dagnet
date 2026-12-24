use crate::proxy::groups::{end, graph};
use crate::proxy::{helpers::owner, test_types::AssetGroupTestCase};
use crate::{
    location_helpers::create_location,
    store_helpers::{close_test_store, migrate_store, open_test_store, run},
    store_test_types::Backend,
};
use axum::{
    body::{Body, to_bytes},
    http::Request,
};
use chrono::{Duration, Utc};
use dagnet_auth::access::main::people::bootstrap_user::bootstrap_user;
use dagnet_auth::credentials::models::AuditContext;
use dagnet_auth::credentials::{main::tokens::issue_token::issue_token, models::CredentialScope};
use dagnet_core::digest::main::sha256_hex::sha256_hex;
use dagnet_server::api::{
    main::transport::publication_routes::publication_routes,
    models::{MachineRelease, PublicationGrant, PublicationStore},
};
use dagnet_server::launchers::models::LauncherScope;
use dagnet_server::launchers::types::SupervisedWorker;
use dagnet_server::run_output::main::open_output_store::open_output_store;
use dagnet_server::runs::main::requests::member_retry_in::member_retry_in;
use dagnet_server::runs::models::{RerunRequest, RetryMemberRequest, RetryMemberScope, RunOutcome};
use dagnet_server::scheduler::main::rerun_person_run::rerun_person_run;
use dagnet_server::scheduler::models::{
    AssetClaim, AssetRunHost, AssetScheduler, AssetWorker, SchedulerState,
};
use dagnet_store::store::main::commit::commit;
use dagnet_store::store::main::read_records::read_records;
use serde_json::{Value, json};
use std::collections::BTreeSet;
use tower::ServiceExt;
use uuid::Uuid;

#[test]
fn given_a_job_group_when_a_member_fails_and_a_person_retries_it_then_the_group_runs_its_members_in_order_and_succeeds()
 {
    let test_cases = [
        AssetGroupTestCase {
            description: "SQLite",
            backend: Backend::Sqlite,
            expected_published: [Value::Null, Value::Null, Value::Null, Value::Null, json!(1)],
            expected_group_status: "success",
        },
        AssetGroupTestCase {
            description: "PostgreSQL",
            backend: Backend::Postgres,
            expected_published: [Value::Null, Value::Null, Value::Null, Value::Null, json!(1)],
            expected_group_status: "success",
        },
    ];
    for test_case in test_cases {
        run(async {
            let Some(fixture) = open_test_store(test_case.backend).await else {
                return;
            };
            let store = &fixture.store;
            migrate_store(store).await.expect("migrate");
            let context = AuditContext {
                actor: "orders-admin".into(),
                granting_role: "admin".into(),
                request_id: Uuid::now_v7(),
                ip_address: None,
            };
            let administrator = bootstrap_user(store, &context, "orders-admin")
                .await
                .expect("administrator");
            let location_id = create_location(store, "orders", "orders-admin")
                .await
                .expect("location");
            let token = issue_token(
                store,
                &owner(),
                CredentialScope::Location { location_id },
                Utc::now() + Duration::hours(1),
            )
            .await
            .expect("token");
            let root = tempfile::tempdir().expect("artifacts");
            let objects = open_output_store(format!("file://{}", root.path().display()), None)
                .expect("objects");
            let release = MachineRelease {
                product: "DagNet",
                header: "x-dagnet-version",
                version: || Some("test"),
            };
            let targets = [(
                "dev".into(),
                PublicationStore {
                    objects,
                    allow_named_snapshots: false,
                },
            )];
            let routes = publication_routes(store, release, std::sync::Arc::new(targets.into()))
                .with_state(store.clone());
            let send = async |request: Request<Body>| {
                let response = routes.clone().oneshot(request).await.expect("route");
                let status = response.status().as_u16();
                let bytes = to_bytes(response.into_body(), 65536).await.expect("body");
                (
                    status,
                    serde_json::from_slice::<Value>(&bytes).expect("JSON reply"),
                )
            };
            let submit =
                format!("/api/v1/locations/{location_id}/targets/dev/snapshots/default/requests");
            let grant = PublicationGrant {
                location_id,
                target: "dev".into(),
                scheduled: true,
            };
            let digest = sha256_hex(b"orders");
            let uploaded = send(
                Request::put(format!(
                    "/api/v1/locations/{location_id}/targets/dev/snapshots/default/bundles/{digest}/6"
                ))
                .extension(grant.clone())
                .body(Body::from("orders"))
                .expect("request"),
            )
            .await;
            assert_eq!(uploaded, (200, json!(true)));
            let source = json!({"code_hash":digest,"env_hash":"b".repeat(64),"size":6,"uri":"file:///ignored","dirty":false});
            let group = json!({"description":"Nightly","jobs":["orders_only_job","counted_job"]});
            let publish = async |declared: &Value| {
                let (status, id) = send(
                    Request::post(&submit)
                        .header("content-type", "application/json")
                        .extension(grant.clone())
                        .body(Body::from(source.to_string()))
                        .expect("request"),
                )
                .await;
                assert_eq!(status, 200, "{}: {id}", test_case.description);
                send(
                    Request::post(format!("{submit}/{}", id.as_str().expect("id")))
                        .header("authorization", format!("Bearer {}", token.bearer))
                        .header("x-dagnet-version", "test")
                        .header("content-type", "application/json")
                        .body(Body::from(graph(declared).to_string()))
                        .expect("request"),
                )
                .await
                .1
            };
            let mut published = Vec::new();
            for declared in [
                json!({"description":"Nightly","jobs":["orders_only_job","missing_job"]}),
                json!({"description":"Nightly","jobs":["orders_only_job","counted_job"],"retry":{"retries":1}}),
                json!({"description":"Nightly","jobs":["orders_only_job","counted_job"],
                    "dependencies":{"counted_job":{"not_before":"25:00"}}}),
                json!({"description":"Nightly","jobs":["orders_only_job","counted_job"],
                    "dependencies":{"on_failure":"partial"}}),
                group.clone(),
            ] {
                published.push(publish(&declared).await);
            }
            assert_eq!(
                published, test_case.expected_published,
                "{}: only the valid group publishes",
                test_case.description
            );
            let state = SchedulerState::new(Uuid::now_v7());
            let (state, cycle) = SchedulerState::scheduler_cycle::<AssetScheduler>(store, state)
                .await
                .expect("schedule");
            assert!(cycle.leader && cycle.ticks > 0);
            let queued: Vec<Value> = read_records(
                store,
                "SELECT run_id, job_key, kind, parent_run_id FROM dgn_runs ORDER BY kind, job_key",
                vec![],
            )
            .await
            .expect("queued runs");
            let kinds: Vec<(&str, &str, bool)> = queued
                .iter()
                .map(|row| {
                    (
                        row["job_key"].as_str().unwrap_or_default(),
                        row["kind"].as_str().unwrap_or_default(),
                        row["parent_run_id"].is_null(),
                    )
                })
                .collect();
            assert_eq!(
                kinds,
                [
                    ("nightly_job_group", "group", true),
                    ("counted_job", "job", false),
                    ("orders_only_job", "job", false)
                ],
                "{}",
                test_case.description
            );
            let group_run: Uuid =
                serde_json::from_value(queued[0]["run_id"].clone()).expect("group run");
            let session = (store, state.lease().expect("leader"));
            let scope = LauncherScope {
                location_id,
                target: "dev",
                server_url: "http://localhost",
                max_workers: std::num::NonZeroUsize::MIN,
                pool_caps: &Default::default(),
            };
            let eligible = BTreeSet::from([(location_id, "dev".to_owned())]);
            let advance = async || {
                AssetWorker::advance(session, scope, &eligible)
                    .await
                    .expect("advance groups");
            };
            let claim = async || AssetClaim::next(session, scope).await.expect("claim");
            advance().await;
            let first = claim().await.expect("the member nothing waits for");
            assert_eq!(first.request.job_key, "orders_only_job");
            assert!(
                claim().await.is_none(),
                "counted_job waits for orders_only_job"
            );
            end(
                session,
                &first,
                &[
                    ("asset:orders", RunOutcome::Failed),
                    ("asset:returns", RunOutcome::Success),
                ],
            )
            .await;
            let retry = RetryMemberRequest {
                run_id: Uuid::now_v7(),
                job_group_run_id: group_run,
                job_key: "orders_only_job".into(),
                scope: RetryMemberScope::UnfinishedNodes,
                reason: "try again".into(),
            };
            for expected in [true, false] {
                let (transaction, created) =
                    member_retry_in::<AssetRunHost>(store, (&context, administrator), &retry)
                        .await
                        .expect("retry the member");
                commit(transaction).await.expect("commit the retry");
                assert_eq!(
                    created, expected,
                    "{}: a replay changes nothing",
                    test_case.description
                );
            }
            assert_eq!(
                publish(
                    &json!({"description":"Nightly again","jobs":["orders_only_job","counted_job"]})
                )
                .await,
                json!(2),
                "{}: a newer version before the retry starts",
                test_case.description
            );
            advance().await;
            let second = claim().await.expect("the retried member");
            assert_eq!(
                (
                    second
                        .request
                        .selection
                        .iter()
                        .map(String::as_str)
                        .collect::<Vec<_>>(),
                    second.request.snapshot_id == first.request.snapshot_id
                ),
                (vec!["asset:orders"], false),
                "{}: the retry moves to the newer version and builds only what failed",
                test_case.description
            );
            assert_eq!(
                (
                    second.request.job_key.as_str(),
                    second.request.member_attempt,
                    second.request.rerun_of_run_id
                ),
                ("orders_only_job", Some(2), Some(first.request.run_id)),
                "{}",
                test_case.description
            );
            end(session, &second, &[("asset:orders", RunOutcome::Success)]).await;
            advance().await;
            let third = claim().await.expect("the member that waited");
            assert_eq!(third.request.job_key, "counted_job");
            end(session, &third, &[("check:counted", RunOutcome::Success)]).await;
            advance().await;
            let ended: Vec<Value> = read_records(
                store,
                "SELECT status FROM dgn_runs WHERE run_id=$1",
                vec![dagnet_store::store::models::Parameter::Id(group_run)],
            )
            .await
            .expect("group run");
            assert_eq!(
                ended[0]["status"], test_case.expected_group_status,
                "{}",
                test_case.description
            );
            let rerun = RerunRequest {
                run_id: Uuid::now_v7(),
                source_run_id: first.request.run_id,
                from_failure: false,
                reason: "again on its own".into(),
                priority: 0,
                nodes: Vec::new(),
            };
            rerun_person_run(store, (&context, administrator), &rerun)
                .await
                .expect("rerun a member of the ended group");
            let alone = claim().await.expect("the rerun starts on its own");
            assert_eq!(
                (
                    alone.request.run_id,
                    alone.request.parent_run_id,
                    alone.request.member_attempt
                ),
                (rerun.run_id, None, None),
                "{}: a member's rerun runs outside its group",
                test_case.description
            );
            close_test_store(fixture).await;
        });
    }
}
