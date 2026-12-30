use crate::proxy::groups::serve_calendar;
use crate::proxy::test_types::{PublicationTestCase, Published};
use crate::{
    store_helpers::{close_test_store, migrate_store, open_test_store, run},
    store_test_types::Backend,
};
use chrono::{Duration, Utc};
use dagnet_server::{
    calendars::{
        main::{
            complete_calendar::complete_calendar, poll_calendar::poll_calendar,
            poll_calendar_request::poll_calendar_request,
        },
        models::{CalendarAnswer, CalendarReply, CalendarRequest},
    },
    scheduler::models::{AssetScheduler, SchedulerState},
};
use dagnet_store::store::{
    main::{begin::begin, commit::commit, query::query, read_records::read_records},
    models::TransactionMode,
};
use serde_json::{Value, json};
use uuid::Uuid;

#[test]
fn given_a_watched_location_when_it_returns_after_coverage_ends_then_the_gap_runs_once() {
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
            let setup = Published::new(store).await;
            let scope = (setup.location_id, "dev");
            let start = chrono::DateTime::from_timestamp_micros(Utc::now().timestamp_micros())
                .expect("clock")
                - Duration::minutes(3);
            let boundary = start + Duration::minutes(2) + Duration::nanoseconds(417);
            let graph = json!({"Ok":{
                "nodes":[{"id":"asset:orders","kind":"asset"}],
                "jobs":{"orders":{"description":"Read orders","selection":["asset:orders"]}},
                "schedules":{"delivery":{"description":"Delivery dates","job_key":"orders","schedule":{"kind":"calendar","times":[],"refresh_at":start+Duration::minutes(1)}}},
                "calendar_renewals":{"delivery":{"callback":"orders.delivery","evaluated_through":boundary,"horizon_seconds":3600}}
            }});
            assert_eq!(
                dagnet_store::store::testing::with_database_clock(
                    start,
                    setup.publish_graph(&graph)
                )
                .await,
                json!(test_case.expected_generation),
                "{}",
                test_case.description
            );
            // The host publishes snapshots itself and doesn't install the checkout component.
            let mut tx = begin(store, TransactionMode::Write).await.expect("fixture");
            for table in [
                "publication_approvals",
                "publications",
                "development_locations",
            ] {
                tx = query(
                    tx,
                    &format!("ALTER TABLE {{prefix}}{table} RENAME TO standalone_{table}"),
                    vec![],
                )
                .await
                .expect("remove standalone tables")
                .0;
            }
            commit(tx).await.expect("host schema");
            let session = Uuid::now_v7();
            let poll = async || {
                poll_calendar_request(store, scope, session)
                    .await
                    .expect("host poll")
            };
            assert!(poll().await.is_none());
            let (state, cycle) = SchedulerState::scheduler_cycle::<AssetScheduler>(
                store,
                SchedulerState::new(Uuid::now_v7()),
            )
            .await
            .expect("empty");
            assert_eq!(cycle.ticks, 0);
            let request = poll().await.expect("pending");
            assert_eq!(request.start, boundary);
            assert_eq!(poll().await.as_ref(), Some(&request));
            let snapshot = request.snapshot_id;
            let end = request.end;
            use dagnet_server::location_health::main::recent_health::recent_health;
            let tx = begin(store, TransactionMode::Read)
                .await
                .expect("health read");
            let (tx, standalone) = recent_health::<dagnet_server::scheduler::models::AssetReport>(
                tx,
                scope.0,
                Some(scope.1),
            )
            .await
            .expect("standalone check-in");
            assert_eq!(standalone.len(), 1);
            let (tx, host) =
                recent_health::<crate::proxy::test_types::HostReport>(tx, scope.0, None)
                    .await
                    .expect("host health after renewal poll");
            assert!(host.is_empty());
            commit(tx).await.expect("finish health read");
            let problems = async || {
                dagnet_server::problems::main::read_person_problems::read_person_problems::<
                    dagnet_server::access::models::Action,
                    dagnet_server::scheduler::models::AssetRunHost,
                >(
                    store,
                    &dagnet_server::scheduler::models::AssetRunHost,
                    setup.administrator,
                    dagnet_server::api::models::DefaultRole::Viewer,
                )
                .await
                .expect("calendar progress without a publications table")
            };
            let pending = problems().await.calendar_renewals;
            assert_eq!(pending.len(), 1);
            assert_eq!(pending[0].generation, 1);
            assert!(pending[0].pending_since.is_some());
            assert!(pending[0].recent_heartbeat.is_some());
            let answer = CalendarAnswer::Completed {
                times: vec![boundary, boundary],
                evaluated_through: request.end,
                refresh_at: request.end - Duration::minutes(10),
            };
            assert_eq!(
                complete_calendar(store, scope, CalendarReply { request, answer })
                    .await
                    .expect("reply"),
                "renewed"
            );
            assert!(poll().await.is_none());
            let renewed = problems().await.calendar_renewals;
            assert_eq!(renewed[0].evaluated_through, end);
            assert!(renewed[0].pending_since.is_none());
            assert!(renewed[0].renewed_at.is_some());
            // Return to the standalone run host for dispatch and restart recovery.
            let mut tx = begin(store, TransactionMode::Write).await.expect("fixture");
            for table in [
                "publications",
                "publication_approvals",
                "development_locations",
            ] {
                tx = query(
                    tx,
                    &format!("ALTER TABLE standalone_{table} RENAME TO {{prefix}}{table}"),
                    vec![],
                )
                .await
                .expect("restore standalone tables")
                .0;
            }
            commit(tx).await.expect("standalone schema");
            let (state, cycle) = SchedulerState::scheduler_cycle::<AssetScheduler>(store, state)
                .await
                .expect("catch up");
            assert_eq!(cycle.ticks, 1);
            let (_, cycle) = SchedulerState::scheduler_cycle::<AssetScheduler>(store, state)
                .await
                .expect("repeat");
            assert_eq!(cycle.ticks, 0);
            let tx = begin(store, TransactionMode::Write)
                .await
                .expect("takeover");
            let (tx, _) = query(tx, "DELETE FROM dgn_scheduler_lease", vec![])
                .await
                .expect("release");
            commit(tx).await.expect("released");
            let (_, cycle) = SchedulerState::scheduler_cycle::<AssetScheduler>(
                store,
                SchedulerState::new(Uuid::now_v7()),
            )
            .await
            .expect("recover consumed date");
            assert_eq!(cycle.ticks, 0, "{}", test_case.description);
            let runs:Vec<Value>=read_records(store,"SELECT r.snapshot_id,(SELECT COUNT(*) FROM dgn_snapshots) AS versions,(SELECT COUNT(*) FROM dgn_publications) AS publications FROM dgn_runs r",vec![]).await.expect("runs");
            assert_eq!(
                runs,
                vec![json!({"snapshot_id":snapshot,"versions":1,"publications":1})]
            );
            close_test_store(fixture).await;
        });
    }
}

#[test]
fn given_a_renewed_calendar_when_the_scheduler_restarts_then_it_recovers_dates_and_fences_old_replies()
 {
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
            let setup = Published::new(store).await;
            let scope = (setup.location_id, "dev");
            let boundary = Utc::now() + Duration::minutes(30);
            let graph = json!({"Ok":{"nodes":[{"id":"asset:orders","kind":"asset"}],"jobs":{"orders":{"description":"Read orders","selection":["asset:orders"]}},"schedules":{"delivery":{"description":"Delivery dates","job_key":"orders","schedule":{"kind":"calendar","times":[],"refresh_at":Utc::now()-Duration::seconds(2)}}},"calendar_renewals":{"delivery":{"callback":"orders.delivery","evaluated_through":boundary,"horizon_seconds":3600}}}});
            assert_eq!(
                setup.publish_graph(&graph).await,
                json!(test_case.expected_generation),
                "{}",
                test_case.description
            );
            let cycle = async |state| {
                SchedulerState::scheduler_cycle::<AssetScheduler>(store, state)
                    .await
                    .expect("cycle")
                    .0
            };
            let poll = async || -> CalendarRequest {
                let work = poll_calendar(store, scope, Uuid::now_v7())
                    .await
                    .expect("poll")
                    .expect("work");
                serde_json::from_value(work["request"].clone()).expect("calendar")
            };
            let reply = async |request: CalendarRequest, times: Vec<_>| {
                let answer = CalendarAnswer::Completed {
                    times,
                    evaluated_through: request.end,
                    refresh_at: boundary,
                };
                complete_calendar(store, scope, CalendarReply { request, answer })
                    .await
                    .expect("reply")
            };
            let state = cycle(SchedulerState::new(Uuid::now_v7())).await;
            use dagnet_server::{
                access::models::Action, api::models::DefaultRole,
                problems::main::read_person_problems::read_person_problems,
                scheduler::models::AssetRunHost,
            };
            let reader =
                dagnet_auth::credentials::main::identities::create_principal::create_principal(
                    store,
                    &crate::proxy::helpers::owner(),
                    "calendar-reader",
                )
                .await
                .expect("reader");
            let progress = async |role| {
                read_person_problems::<Action, AssetRunHost>(store, &AssetRunHost, reader, role)
                    .await
                    .expect("problems")
                    .calendar_renewals
            };
            assert!(progress(DefaultRole::None).await.is_empty());
            let offline = progress(DefaultRole::Viewer).await;
            assert_eq!(offline.len(), 1);
            assert_eq!(offline[0].evaluated_through, boundary);
            assert!(offline[0].pending_since.is_some());
            assert!(offline[0].recent_heartbeat.is_none());
            let first = poll().await;
            assert_eq!(poll().await, first);
            assert!(
                progress(DefaultRole::Viewer).await[0]
                    .recent_heartbeat
                    .is_some()
            );
            assert!(
                complete_calendar(
                    store,
                    (setup.location_id, "other"),
                    CalendarReply {
                        request: first.clone(),
                        answer: CalendarAnswer::SourceUnavailable
                    }
                )
                .await
                .is_err()
            );
            assert_eq!(reply(first.clone(), vec![boundary]).await, "renewed");
            let mut tx = begin(store, TransactionMode::Write).await.expect("write");
            for sql in [
                "UPDATE dgn_triggers SET definition_json='{}'",
                "UPDATE dgn_trigger_state SET next_due_at=NULL",
                "DELETE FROM dgn_scheduler_lease",
            ] {
                (tx, _) = query(tx, sql, vec![]).await.expect("simulate recovery");
            }
            commit(tx).await.expect("commit");
            drop(state);
            let state = cycle(SchedulerState::new(Uuid::now_v7())).await;
            let rows:Vec<Value>=read_records(store,"SELECT t.definition_json,s.next_due_at,(SELECT COUNT(*) FROM dgn_calendar_results) AS facts FROM dgn_triggers t JOIN dgn_trigger_state s ON s.trigger_id=t.trigger_id",vec![]).await.expect("recovered");
            assert_eq!(rows[0]["facts"], 2);
            assert_eq!(
                rows[0]["definition_json"]["schedule"]["times"],
                json!([boundary])
            );
            assert!(rows[0]["next_due_at"].is_string());
            assert_eq!(setup.publish_graph(&graph).await, json!(2));
            let state = cycle(state).await;
            let second = poll().await;
            assert_ne!(second.snapshot_id, first.snapshot_id);
            serve_calendar(store, second.snapshot_id, &graph).await;
            assert_eq!(poll().await, second);
            serve_calendar(store, first.snapshot_id, &graph).await;
            let restored: Vec<Value> =
                read_records(store, "SELECT definition_json FROM dgn_triggers", vec![])
                    .await
                    .expect("rollback");
            assert_eq!(
                restored[0]["definition_json"]["schedule"]["times"],
                json!([boundary])
            );
            serve_calendar(store, second.snapshot_id, &graph).await;
            let state = cycle(state).await;
            let reactivated = poll().await;
            assert_ne!(reactivated.activation, second.activation);
            assert_eq!(reply(second, vec![boundary]).await, "superseded");
            assert_eq!(poll().await, reactivated);
            assert_eq!(setup.publish_graph(&graph).await, json!(3));
            assert_eq!(reply(reactivated, vec![boundary]).await, "superseded");
            let state = cycle(state).await;
            let third = poll().await;
            assert_eq!(reply(third.clone(), vec![third.end]).await, "failed");
            let failed = progress(DefaultRole::Viewer).await;
            assert_eq!(failed[0].generation, 3);
            assert_eq!(failed[0].failure.as_deref(), Some("invalid_window"));
            assert!(failed[0].retry_at.is_some());
            assert!(failed[0].pending_since.is_none());
            assert_eq!(reply(third, Vec::new()).await, "failed");
            let state = cycle(state).await;
            assert!(
                poll_calendar(store, scope, Uuid::now_v7())
                    .await
                    .expect("backoff")
                    .is_none()
            );
            assert_eq!(setup.publish_graph(&graph).await, json!(4));
            let state = cycle(state).await;
            let fourth = poll().await;
            let tx = begin(store, TransactionMode::Write).await.expect("pause");
            let (tx, _) = query(
                tx,
                "UPDATE dgn_trigger_state SET status='paused',status_override='paused'",
                vec![],
            )
            .await
            .expect("paused");
            commit(tx).await.expect("commit pause");
            assert_eq!(reply(fourth, Vec::new()).await, "renewed");
            assert_eq!(setup.publish_graph(&graph).await, json!(5));
            let _state = cycle(state).await;
            assert!(
                poll_calendar(store, scope, Uuid::now_v7())
                    .await
                    .expect("paused")
                    .is_none()
            );
            let tx = begin(store, TransactionMode::Write).await.expect("resume");
            let (tx, _) = query(
                tx,
                "UPDATE dgn_trigger_state SET status='running',status_override=NULL",
                vec![],
            )
            .await
            .expect("resume");
            commit(tx).await.expect("commit resume");
            let _state = cycle(_state).await;
            let last = poll().await;
            let expired = dagnet_store::store::testing::with_database_clock(
                last.expires_at,
                reply(last.clone(), vec![boundary]),
            )
            .await;
            assert_eq!(expired, "expired");
            assert_eq!(reply(last, Vec::new()).await, "expired");
            let mut invalid = graph.clone();
            invalid["Ok"]["calendar_renewals"]["delivery"]["horizon_seconds"] = json!(0);
            assert_eq!(setup.publish_graph(&invalid).await, Value::Null);
            let failures: Vec<Value> = read_records(store,
                "SELECT error FROM dgn_publications WHERE generation IS NULL AND completed_at IS NOT NULL",
                vec![]).await.expect("publication failures");
            assert_eq!(failures.len(), 1);
            assert!(
                failures[0]["error"]
                    .as_str()
                    .expect("reason")
                    .contains("positive horizon")
            );
            assert_eq!(setup.publish_graph(&graph).await, json!(6));
            let tx = begin(store, TransactionMode::Write)
                .await
                .expect("old location");
            let (tx, _) = query(
                tx,
                "UPDATE dgn_location_instances SET health_json='{}'",
                vec![],
            )
            .await
            .expect("remove capability");
            commit(tx).await.expect("old heartbeat");
            let _ = cycle(_state).await;
            let failures: Vec<Value> = read_records(
                store,
                "SELECT failure FROM dgn_calendar_results WHERE failure='unsupported'",
                vec![],
            )
            .await
            .expect("unsupported");
            assert_eq!(failures, vec![json!({"failure":"unsupported"})]);
            close_test_store(fixture).await;
        });
    }
}

#[test]
fn given_a_finite_calendar_when_rolled_back_then_only_the_outgoing_due_time_runs() {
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
            let setup = Published::new(store).await;
            let start =
                chrono::DateTime::from_timestamp(Utc::now().timestamp() - 600, 0).expect("start");
            let date = |seconds| start + Duration::seconds(seconds);
            let schedule = json!({"kind":"calendar","times":[date(125)],"refresh_at":date(1000)});
            let renewals = json!({});
            let second_date = date(175);
            let first = crate::proxy::groups::calendar_graph(schedule, renewals);
            assert_eq!(
                crate::proxy::groups::switch_calendar(store, &setup, (start, second_date, first))
                    .await,
                json!(test_case.expected_generation),
                "{}",
                test_case.description
            );
            assert_eq!(
                crate::proxy::groups::catch_up(store).await,
                (Some(date(175)), None)
            );
            close_test_store(fixture).await;
        });
    }
}
#[test]
fn given_an_outage_across_rollback_when_renewed_then_only_the_active_gap_runs_after_restart() {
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
            let setup = Published::new(store).await;
            let start =
                chrono::DateTime::from_timestamp(Utc::now().timestamp() - 600, 0).expect("start");
            let date = |seconds| start + Duration::seconds(seconds);
            let schedule = json!({"kind":"calendar","times":[],"refresh_at":date(30)});
            let renewals = json!({"delivery":{"callback":"orders.delivery","evaluated_through":date(50),"horizon_seconds":3600}});
            let second_date = date(800);
            let first = crate::proxy::groups::calendar_graph(schedule, renewals);
            assert_eq!(
                crate::proxy::groups::switch_calendar(store, &setup, (start, second_date, first))
                    .await,
                json!(test_case.expected_generation),
                "{}",
                test_case.description
            );
            SchedulerState::scheduler_cycle::<AssetScheduler>(
                store,
                SchedulerState::new(Uuid::now_v7()),
            )
            .await
            .expect("request");
            let scope = (setup.location_id, "dev");
            let work = poll_calendar(store, scope, Uuid::now_v7())
                .await
                .expect("poll")
                .expect("work");
            let request: CalendarRequest =
                serde_json::from_value(work["request"].clone()).expect("calendar");
            assert_eq!(request.start, date(50));
            let answer = CalendarAnswer::Completed {
                evaluated_through: request.end,
                refresh_at: date(900),
                times: vec![date(75), date(125), date(850)],
            };
            assert_eq!(
                complete_calendar(store, scope, CalendarReply { request, answer })
                    .await
                    .expect("accept"),
                "renewed"
            );
            let tx = begin(store, TransactionMode::Write).await.expect("restart");
            let (tx, _) = query(tx, "DELETE FROM dgn_scheduler_lease", vec![])
                .await
                .expect("release");
            commit(tx).await.expect("commit");
            assert_eq!(
                crate::proxy::groups::catch_up(store).await,
                (Some(date(75)), Some(date(850)))
            );
            close_test_store(fixture).await;
        });
    }
}
