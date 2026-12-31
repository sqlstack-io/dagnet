use crate::proxy::groups::end;
use crate::proxy::test_types::AssetGroupTestCase;
use crate::proxy::test_types::Published;
use crate::{
    store_helpers::{close_test_store, migrate_store, open_test_store, run},
    store_test_types::Backend,
};
use dagnet_auth::credentials::constants::ANONYMOUS_PRINCIPAL;
use dagnet_server::runs::main::requests::member_retry_in::member_retry_in;
use dagnet_server::runs::models::{RerunRequest, RetryMemberRequest, RetryMemberScope, RunOutcome};
use dagnet_server::sandbox_workers::models::SandboxWorkerScope;
use dagnet_server::sandbox_workers::types::SupervisedRunProcess;
use dagnet_server::scheduler::main::rerun_person_run::rerun_person_run;
use dagnet_server::scheduler::models::{
    AssetClaim, AssetRunHost, AssetRunProcess, AssetScheduler, SchedulerState,
};
use dagnet_store::store::errors::ControlError;
use dagnet_store::store::main::commit::commit;
use dagnet_store::store::main::read_records::read_records;
use serde_json::{Value, json};
use std::collections::BTreeSet;
use uuid::Uuid;

#[test]
fn given_a_job_group_when_a_member_fails_and_a_person_retries_it_then_the_group_runs_its_members_in_order_and_succeeds()
 {
    let test_cases = [
        AssetGroupTestCase {
            description: "SQLite",
            backend: Backend::Sqlite,
            expected_published: [Value::Null, Value::Null, Value::Null, json!(1)],
            expected_group_status: "success",
        },
        AssetGroupTestCase {
            description: "PostgreSQL",
            backend: Backend::Postgres,
            expected_published: [Value::Null, Value::Null, Value::Null, json!(1)],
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
            let setup = Published::new(store).await;
            let (location_id, context, administrator) =
                (setup.location_id, &setup.context, setup.administrator);
            let group = json!({"description":"Nightly","jobs":["orders_only_job","counted_job"]});
            let publish = async |declared: &Value| setup.publish(declared).await;
            let mut published = Vec::new();
            for declared in [
                json!({"description":"Nightly","jobs":["orders_only_job","missing_job"]}),
                json!({"description":"Nightly","jobs":["orders_only_job","counted_job"],"retry":{"retries":1}}),
                json!({"description":"Nightly","jobs":["orders_only_job","counted_job"],
                    "dependencies":{"counted_job":{"not_before":"25:00"}}}),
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
            let scope = SandboxWorkerScope {
                location_id,
                target: "dev",
                server_url: "http://localhost",
                slots: std::num::NonZeroUsize::MIN,
                job_concurrency_caps: &Default::default(),
            };
            let eligible = BTreeSet::from([(location_id, "dev".to_owned())]);
            let advance = async || {
                AssetRunProcess::advance(session, scope, &eligible)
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
                    member_retry_in::<AssetRunHost>(store, (context, administrator), &retry)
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
                (vec!["asset:orders"], true),
                "{}: the retry keeps the group's checkout and builds only what failed",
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
            assert_eq!(third.request.snapshot_id, first.request.snapshot_id);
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
            let missing = RerunRequest {
                source_run_id: Uuid::now_v7(),
                ..rerun.clone()
            };
            assert!(matches!(
                rerun_person_run(store, (context, ANONYMOUS_PRINCIPAL), &missing).await,
                Err(ControlError::Denied { .. })
            ));
            assert!(matches!(
                rerun_person_run(store, (context, administrator), &missing).await,
                Err(ControlError::Invalid(message)) if message == "source run was not found"
            ));
            rerun_person_run(store, (context, administrator), &rerun)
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
