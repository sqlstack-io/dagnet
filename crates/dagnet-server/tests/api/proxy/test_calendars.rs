use crate::proxy::test_types::{PublicationTestCase, Published};
use crate::{
    store_helpers::{close_test_store, migrate_store, open_test_store, run},
    store_test_types::Backend,
};
use chrono::{Duration, Utc};
use dagnet_server::{
    calendars::{
        main::{complete_calendar::complete_calendar, poll_calendar::poll_calendar},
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
            let first = poll().await;
            assert_eq!(poll().await, first);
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
            assert_eq!(setup.publish_graph(&graph).await, json!(3));
            assert_eq!(reply(second, vec![boundary]).await, "superseded");
            let state = cycle(state).await;
            let third = poll().await;
            assert_eq!(reply(third.clone(), vec![third.end]).await, "failed");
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
            close_test_store(fixture).await;
        });
    }
}
