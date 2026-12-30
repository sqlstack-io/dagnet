use crate::proxy::{
    helpers::{PAGE, owner, service_account},
    test_types::PublicationTestCase,
};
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
use dagnet_auth::credentials::{main::tokens::issue_token::issue_token, models::CredentialScope};
use dagnet_core::digest::main::sha256_hex::sha256_hex;
use dagnet_server::api::{
    main::transport::publication_routes::publication_routes,
    models::{MachineRelease, PublicationGrant, PublicationStore},
};
use dagnet_server::run_output::main::open_output_store::open_output_store;
use dagnet_server::scheduler::models::{AssetScheduler, SchedulerState};
use dagnet_store::store::main::read_records::read_records;
use serde_json::{Value, json};
use tower::ServiceExt;

#[test]
fn given_a_named_grant_when_publishing_then_only_the_location_can_report_compilation() {
    let test_cases = [
        PublicationTestCase {
            description: "SQLite",
            backend: Backend::Sqlite,
            expected_generation: 1,
        },
        PublicationTestCase {
            description: "PostgreSQL",
            backend: Backend::Postgres,
            expected_generation: 1,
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
            let token = issue_token(
                store,
                &owner(),
                CredentialScope::Location { location_id },
                Utc::now() + Duration::hours(1),
            )
            .await
            .expect("token");
            let root = tempfile::tempdir().expect("artifacts");
            let uri = format!("file://{}", root.path().display());
            let objects = open_output_store(uri.clone(), None).expect("objects");
            let release = MachineRelease {
                product: "DagNet",
                header: "x-dagnet-version",
                version: || Some("test"),
            };
            let targets = [(
                "dev".into(),
                PublicationStore {
                    objects,
                    allow_named_snapshots: true,
                },
            )];
            let routes = dagnet_server::api::main::transport::health_routes::health_routes()
                .merge(publication_routes(
                    store,
                    release,
                    std::sync::Arc::new(targets.into()),
                ))
                .with_state(store.clone());
            let base = format!("/api/v1/locations/{location_id}/targets/dev/snapshots");
            let publisher = PublicationGrant {
                location_id,
                target: "dev".into(),
                scheduled: false,
            };
            let send = async |request: Request<Body>| {
                let response = routes.clone().oneshot(request).await.expect("route");
                let status = response.status().as_u16();
                let bytes = to_bytes(response.into_body(), 65536).await.expect("body");
                (
                    status,
                    serde_json::from_slice::<Value>(&bytes).expect("JSON reply"),
                )
            };
            let digest = sha256_hex(b"orders");
            let key = format!("bundles/{digest}/6");
            let host = dagnet_server::api::main::transport::host_publication_routes::host_publication_routes(
                store,
                (MachineRelease { product: "SQLBuild", header: "x-sqlbuild-version", version: || Some("test") }, PAGE.browser.key_prefix),
                std::sync::Arc::new([("dev".into(), PublicationStore {
                    objects: open_output_store(uri.clone(), None).expect("objects"),
                    allow_named_snapshots: false,
                })].into()),
                axum::Router::new(),
            ).with_state(store.clone());
            let scoped =
                dagnet_auth::access::main::service_accounts::create_publisher::create_publisher::<
                    crate::actions::Action,
                >(
                    store,
                    &owner(),
                    ("orders-publish", None, None),
                    (PAGE.browser.key_prefix, location_id, "dev"),
                )
                .await
                .expect("publisher");
            let ordinary = service_account(
                store,
                "orders-reader",
                dagnet_auth::access::models::BuiltinRole::Developer,
            )
            .await;
            for (name, target, credential, expected) in [
                ("default", "dev", &scoped.key.0, 200),
                ("default", "other", &scoped.key.0, 403),
                ("review", "dev", &scoped.key.0, 403),
                ("default", "dev", &ordinary.key.0, 403),
            ] {
                let request = Request::get(format!(
                    "/api/v1/locations/{location_id}/targets/{target}/snapshots/{name}/{key}"
                ))
                .header("authorization", format!("Bearer {credential}"))
                .body(Body::empty())
                .expect("request");
                assert_eq!(
                    host.clone()
                        .oneshot(request)
                        .await
                        .expect("response")
                        .status()
                        .as_u16(),
                    expected
                );
            }
            let upload = format!("{base}/review/{key}");
            assert_eq!(
                host.clone()
                    .oneshot(
                        Request::get(&upload)
                            .extension(publisher.clone())
                            .body(Body::empty())
                            .expect("request")
                    )
                    .await
                    .expect("named disabled")
                    .status()
                    .as_u16(),
                400
            );
            assert_eq!(
                send(Request::get(&upload).body(Body::empty()).expect("request"))
                    .await
                    .0,
                403
            );
            assert_eq!(
                send(
                    Request::get(format!("{base}/default/{key}"))
                        .extension(publisher.clone())
                        .body(Body::empty())
                        .expect("request")
                )
                .await
                .0,
                403
            );
            let put = |body| {
                Request::put(&upload)
                    .extension(publisher.clone())
                    .body(Body::from(body))
                    .expect("request")
            };
            let probe = || {
                Request::get(&upload)
                    .extension(publisher.clone())
                    .body(Body::empty())
                    .expect("request")
            };
            assert_eq!(send(probe()).await, (200, json!(false)));
            assert_eq!(send(put("edited")).await.0, 400);
            assert_eq!(send(put("orders")).await, (200, json!(true)));
            let object = root.path().join(format!("bundles/{digest}.tar.zst"));
            let created = std::fs::metadata(&object)
                .expect("bundle")
                .modified()
                .expect("mtime");
            assert_eq!(send(put("orders")).await, (200, json!(true)));
            assert_eq!(send(probe()).await, (200, json!(true)));
            assert_eq!(
                std::fs::metadata(&object)
                    .expect("bundle")
                    .modified()
                    .expect("mtime"),
                created
            );
            assert_eq!(std::fs::read(&object).expect("stored bytes"), b"orders");
            let request = format!("{base}/review/requests");
            let source = json!({"code_hash":digest,"env_hash":"b".repeat(64),"size":6,"uri":"file:///ignored","dirty":true});
            let (status, id) = send(
                Request::post(&request)
                    .header("content-type", "application/json")
                    .extension(publisher.clone())
                    .body(Body::from(source.to_string()))
                    .expect("request"),
            )
            .await;
            assert_eq!(status, 200, "{}: {id}", test_case.description);
            let result = format!("{request}/{}", id.as_str().expect("id"));
            let machine = |builder: axum::http::request::Builder| {
                builder
                    .header("authorization", format!("bearer {}", token.bearer))
                    .header("x-dagnet-version", "test")
            };
            let (status, pending) = send(
                machine(Request::get(format!("{base}/pending")))
                    .body(Body::empty())
                    .expect("request"),
            )
            .await;
            assert_eq!(status, 200);
            assert_eq!(pending["snapshot_id"], id);
            assert_eq!(
                pending["source"]["uri"],
                format!("{uri}/bundles/{digest}.tar.zst")
            );
            let graph = json!({"Ok":{"nodes":[{"id":"asset:orders","kind":"asset"}]}});
            let report = || Request::post(&result).header("content-type", "application/json");
            assert_eq!(
                send(
                    report()
                        .extension(publisher.clone())
                        .body(Body::from(graph.to_string()))
                        .expect("request")
                )
                .await
                .0,
                401
            );
            assert_eq!(
                send(
                    machine(report())
                        .body(Body::from(graph.to_string()))
                        .expect("request")
                )
                .await,
                (200, json!(test_case.expected_generation))
            );
            assert_eq!(
                send(
                    Request::get(&result)
                        .extension(publisher)
                        .body(Body::empty())
                        .expect("request")
                )
                .await
                .1["generation"],
                test_case.expected_generation
            );
            let boundary = Utc::now() + Duration::hours(1);
            for (name, job, selection, expected) in [
                ("default", "orders_job", "asset:orders", json!(1)),
                ("default", "orders_job", "asset:missing", Value::Null),
                ("default", "orders_job", "asset:orders", json!(2)),
                ("review", "review_job", "asset:orders", json!(2)),
            ] {
                let submit = format!("{base}/{name}/requests");
                let (status, id) = send(
                    Request::post(&submit)
                        .header("content-type", "application/json")
                        .extension(PublicationGrant {
                            location_id,
                            target: "dev".into(),
                            scheduled: name == "default",
                        })
                        .body(Body::from(source.to_string()))
                        .expect("request"),
                )
                .await;
                assert_eq!(status, 200, "{id}");
                let graph = json!({"Ok":{
                    "nodes":[{"id":"asset:orders","kind":"asset"}],
                    "providers":[{"name":name,"class":"shop.Orders","description":"Read orders","path":"orders.py","settings":[],"used_by":[],"nodes":["asset:orders"]}],
                    "jobs":{(job):{"description":"Read orders", "selection":[selection]}},
                    "schedules":{(job):{"description":"Read orders", "job_key":job, "starts_at":Utc::now()-Duration::minutes(2), "schedule":{"kind":"cron","expression":"* * * * *","timezone":"UTC"}},
                        "delivery":{"description":"Delivery dates","job_key":job,"schedule":{"kind":"calendar","times":[],"refresh_at":Utc::now()-Duration::minutes(1)}}},
                    "calendar_renewals":{"delivery":{"callback":"orders.delivery","evaluated_through":boundary,"horizon_seconds":3600}}
                }});
                let reply = send(
                    machine(Request::post(format!(
                        "{submit}/{}",
                        id.as_str().expect("id")
                    )))
                    .header("content-type", "application/json")
                    .body(Body::from(graph.to_string()))
                    .expect("request"),
                )
                .await;
                assert_eq!(reply, (200, expected));
                let rows:Vec<Value>=read_records(store,"SELECT j.job_key,t.snapshot_id FROM dgn_jobs j JOIN dgn_triggers t ON t.snapshot_id=j.snapshot_id AND j.job_key=t.job_key JOIN dgn_trigger_state s ON s.trigger_id=t.trigger_id JOIN dgn_current_snapshots c ON c.snapshot_id=t.snapshot_id WHERE s.next_due_at IS NOT NULL AND t.removed_in_snapshot_id IS NULL",vec![]).await.expect("published schedule");
                assert_eq!(rows.len(), 1);
                assert_eq!(rows[0]["job_key"], "orders_job");
                assert_eq!(
                    rows[0]["snapshot_id"] == id,
                    name == "default" && selection == "asset:orders"
                );
            }
            let viewer =
                dagnet_auth::credentials::main::identities::create_principal::create_principal(
                    store,
                    &owner(),
                    "reader",
                )
                .await
                .expect("reader");
            use dagnet_server::snapshots::models::PublicationQuery;
            for limit in [1, 2] {
                let history = dagnet_server::snapshots::main::list_person_publications::list_person_publications(
                    store,
                    (&owner(), viewer),
                    ((location_id, "dev"), PublicationQuery { limit: Some(limit), ..Default::default() }),
                    dagnet_server::api::models::DefaultRole::Viewer,
                )
                .await
                .expect("recent publications");
                let expected = [
                    (Some("default"), 2, true, Some(6)),
                    (Some("review"), 2, false, Some(6)),
                ];
                assert_eq!(
                    history
                        .iter()
                        .map(|row| (
                            row.snapshot_name.as_deref(),
                            row.generation,
                            row.serving,
                            row.upload_bytes
                        ))
                        .collect::<Vec<_>>(),
                    &expected[..limit as usize]
                );
            }
            let groups =
                dagnet_server::snapshots::main::list_publication_groups::list_publication_groups(
                    store,
                    (&owner(), viewer),
                    (location_id, "dev"),
                    dagnet_server::api::models::DefaultRole::Viewer,
                )
                .await
                .expect("groups");
            assert_eq!(
                groups
                    .iter()
                    .map(|g| (g.name.as_str(), g.retained, g.serving_generation))
                    .collect::<Vec<_>>(),
                [("default", 2, Some(2)), ("review", 2, None)]
            );
            let earlier =
                dagnet_server::snapshots::main::list_person_publications::list_person_publications(
                    store,
                    (&owner(), viewer),
                    (
                        (location_id, "dev"),
                        PublicationQuery {
                            limit: Some(100),
                            name: Some("review".into()),
                            before_generation: groups[1].recent[0].target_generation,
                        },
                    ),
                    dagnet_server::api::models::DefaultRole::Viewer,
                )
                .await
                .expect("older review");
            assert_eq!(
                earlier
                    .iter()
                    .map(|p| (p.snapshot_name.as_deref(), p.generation))
                    .collect::<Vec<_>>(),
                [(Some("review"), 1)]
            );
            let state = SchedulerState::new(uuid::Uuid::now_v7());
            let (state, cycle) = SchedulerState::scheduler_cycle::<AssetScheduler>(store, state)
                .await
                .expect("schedule");
            assert!(cycle.leader && cycle.ticks > 0);
            let (state, _) = SchedulerState::scheduler_cycle::<AssetScheduler>(store, state)
                .await
                .expect("repeat");
            let queued:Vec<Value>=read_records(store,"SELECT r.run_id,r.job_key,n.node_key,e.event_type,e.payload FROM dgn_runs r JOIN dgn_current_snapshots c ON c.snapshot_id=r.snapshot_id JOIN dgn_run_nodes n ON n.run_id=r.run_id JOIN {events} e ON e.run_id=CAST(r.run_id AS TEXT) WHERE r.status='queued' AND n.writes ORDER BY e.storage_id",vec![]).await.expect("run facts");
            assert_eq!(queued.len(), 2);
            assert_eq!(queued[0]["event_type"], "run_requested");
            assert_eq!(queued[1]["event_type"], "run_queued");
            assert_eq!(
                queued[1]["payload"]["request"]["run_id"],
                queued[0]["run_id"]
            );
            assert_eq!(queued[1]["job_key"], "orders_job");
            assert_eq!(queued[1]["node_key"], "asset:orders");
            use dagnet_server::scheduler::models::AssetClaim;
            let session = (store, state.lease().expect("leader"));
            let scope = dagnet_server::sandbox_workers::models::SandboxWorkerScope {
                location_id,
                target: "dev",
                server_url: "http://localhost",
                slots: std::num::NonZeroUsize::MIN,
                job_concurrency_caps: &Default::default(),
            };
            assert!(
                AssetClaim::next(
                    session,
                    dagnet_server::sandbox_workers::models::SandboxWorkerScope {
                        target: "other",
                        ..scope
                    }
                )
                .await
                .expect("other target")
                .is_none()
            );
            let claim = AssetClaim::next(session, scope)
                .await
                .expect("claim")
                .expect("queued");
            assert_eq!(claim.request.run_id.to_string(), queued[0]["run_id"]);
            assert!(
                AssetClaim::next(session, scope)
                    .await
                    .expect("claimed")
                    .is_none()
            );
            let person =
                dagnet_auth::credentials::main::identities::create_principal::create_principal(
                    store,
                    &owner(),
                    "ada",
                )
                .await
                .expect("person");
            let submission = |name: &str| {
                Request::post(format!("{base}/{name}/requests"))
                    .header("content-type", "application/json")
            };
            let (status, failed_id) = send(
                submission("draft")
                    .header("authorization", "Session signed-in")
                    .extension(dagnet_auth::credentials::models::SessionIdentity {
                        session_id: uuid::Uuid::now_v7(),
                        principal_id: person,
                        expires_at: Utc::now() + Duration::hours(1),
                    })
                    .body(Body::from(source.to_string()))
                    .expect("person request"),
            )
            .await;
            assert_eq!(status, 200);
            let response = host
                .oneshot(
                    submission("default")
                        .header("authorization", format!("Bearer {}", scoped.key.0))
                        .body(Body::from(source.to_string()))
                        .expect("service request"),
                )
                .await
                .expect("service publication");
            assert_eq!(response.status(), 200);
            let publishers: Vec<Value> = read_records(store,
                "SELECT name,published_by FROM dgn_publications WHERE published_by IS NOT NULL ORDER BY name",vec![]).await.expect("publishers");
            assert_eq!(
                publishers,
                [
                    json!({"name":"default", "published_by": scoped.account.principal_id}),
                    json!({"name":"draft", "published_by": person}),
                ]
            );
            let failed = machine(Request::post(format!(
                "{base}/draft/requests/{}",
                failed_id.as_str().expect("id")
            )))
            .header("content-type", "application/json")
            .body(Body::from(json!({"Err":"missing orders"}).to_string()))
            .expect("failure");
            assert_eq!(send(failed).await, (200, Value::Null));
            use dagnet_server::api::models::DefaultRole;
            use dagnet_server::snapshots::main::list_snapshot_names::list_snapshot_names;
            let mut target = dagnet_store::snapshots::models::Target {
                location_id,
                target: "dev".into(),
                allow_named_snapshots: true,
            };
            let reader = (&owner(), person);
            assert!(
                list_snapshot_names(store, reader, &target, DefaultRole::None)
                    .await
                    .is_err()
            );
            let choices = list_snapshot_names(store, reader, &target, DefaultRole::Viewer)
                .await
                .expect("names");
            assert_eq!(choices.snapshots.len(), 3);
            let draft = &choices.snapshots[0];
            assert_eq!(draft.name, "draft");
            assert_eq!(draft.published_by.as_deref(), Some("ada"));
            assert_eq!(draft.last_error.as_deref(), Some("missing orders"));
            assert!(draft.snapshot_id.is_none() && draft.generation.is_none());
            assert!(
                choices
                    .snapshots
                    .iter()
                    .any(|row| row.name == "review" && row.generation == Some(2))
            );
            use dagnet_server::declarations::main::read_named_project::read_named_project;
            let caps = Default::default();
            let project = read_named_project(
                store,
                reader,
                (&target, "review"),
                (DefaultRole::Viewer, &caps),
            )
            .await
            .expect("named project");
            assert_eq!(project.jobs.len(), 1);
            assert_eq!(project.jobs[0].job_key, "review_job");
            assert_eq!(project.providers.len(), 1);
            assert_eq!(project.providers[0].name, "review");
            assert_eq!(project.providers[0].jobs, ["review_job"]);
            assert!(project.schedules.contains_key("review_job"));
            assert_eq!(project.nodes[0].key, "asset:orders");
            target.allow_named_snapshots = false;
            assert!(
                read_named_project(
                    store,
                    reader,
                    (&target, "review"),
                    (DefaultRole::Viewer, &caps)
                )
                .await
                .is_err()
            );
            let locked = list_snapshot_names(store, reader, &target, DefaultRole::Viewer)
                .await
                .expect("locked");
            assert_eq!(locked.snapshots.len(), 1);
            assert_eq!(locked.snapshots[0].name, "default");
            let calendar = async |action: &str, body: Value| {
                send(
                    machine(Request::post(format!("{base}/calendars/{action}")))
                        .header("content-type", "application/json")
                        .body(Body::from(body.to_string()))
                        .expect("calendar request"),
                )
                .await
            };
            let (status, work) = calendar("poll", json!(uuid::Uuid::now_v7())).await;
            assert_eq!(status, 200, "{work}");
            assert_eq!(work["request"]["start"], json!(boundary), "{work}");
            assert_eq!(work["source"]["code_hash"], digest);
            let answer = json!({"request":work["request"],"answer":{"outcome":"completed","times":[boundary,boundary],"evaluated_through":work["request"]["end"],"refresh_at":boundary}});
            for _ in 0..2 {
                assert_eq!(
                    calendar("complete", answer.clone()).await,
                    (200, json!("renewed"))
                );
            }
            let rows:Vec<Value>=read_records(store,"SELECT t.snapshot_id,t.definition_json,s.next_due_at FROM dgn_triggers t JOIN dgn_trigger_state s ON s.trigger_id=t.trigger_id WHERE t.name='delivery'",vec![]).await.expect("renewed schedule");
            assert_eq!(rows[0]["snapshot_id"], work["request"]["snapshot_id"]);
            assert_eq!(
                rows[0]["definition_json"]["schedule"]["times"],
                json!([boundary])
            );
            assert!(rows[0]["next_due_at"].is_string());
            close_test_store(fixture).await;
        });
    }
}
