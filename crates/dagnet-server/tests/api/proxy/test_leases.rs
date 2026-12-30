use crate::proxy::{
    claims::claim_run,
    helpers::{owner, rows, start_api_with_authentication, stop_api},
    test_types::LeaseReadTestCase,
};
use crate::{
    location_helpers::create_location,
    store_helpers::{close_test_store, migrate_store, open_test_store, run},
    store_test_types::Backend,
};
use chrono::{Duration, Utc};
use dagnet_api::tls::main::client_builder::client_builder;
use dagnet_auth::credentials::{main::tokens::issue_token::issue_token, models::CredentialScope};
use dagnet_control::inventory::{
    main::advertise::advertise,
    models::{Admission, NodeAttempt, Unit},
};
use dagnet_control::scheduler::main::acquire_lease::acquire_lease;
use dagnet_server::changes::models::Change;
use dagnet_server::evidence::models::RunRecallScope;
use dagnet_server::runs::models::RunOutcome;
use dagnet_server::runs::types::RunReadHost;
use dagnet_server::scheduler::models::{AssetClaim, AssetRunHost, LeaseUpdate, SchedulerState};
use dagnet_store::store::testing::with_database_clock;
use dagnet_store::store::{
    main::{compress::compress, query::query, write::write},
    models::Parameter,
};
use serde_json::Value;
use uuid::Uuid;

#[test]
fn given_a_lease_when_the_run_claim_changes_then_the_old_worker_cannot_read_it() {
    let test_cases = [
        LeaseReadTestCase {
            description: "SQLite run claim",
            backend: Backend::Sqlite,
            expected_amount: 2_000_000,
        },
        LeaseReadTestCase {
            description: "PostgreSQL run claim",
            backend: Backend::Postgres,
            expected_amount: 2_000_000,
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
            let host = Uuid::now_v7();
            let session_id = advertise(
                store,
                (host, None),
                &[Unit {
                    unit_id: "processor".into(),
                    kind: "cpu".into(),
                    capacity_microunits: 4_000_000,
                    divisible: true,
                    memory_bytes: 8 << 30,
                    live_free_bytes: None,
                    attributes: Default::default(),
                }],
            )
            .await
            .expect("worker");
            let scheduler = acquire_lease(store, (host, None))
                .await
                .expect("acquire")
                .expect("leader");
            let leader = &scheduler;
            write(store, |mut tx| async move {
                let body = compress(br#"{"definition":{"resources":{"cpu":2,"memory":"4Gi"}}}"#)?;
                (tx,_) = query(tx,"INSERT INTO dgn_node_definitions(node_hash,body) VALUES('orders',$1)",vec![Parameter::Bytes(body)]).await?;
                for name in ["orders","products","customers","support","inventory","shipments"] {
                    (tx,_) = query(tx,"INSERT INTO dgn_snapshot_nodes(snapshot_id,node_key,node_kind,node_hash) SELECT snapshot_id,$2,'asset','orders' FROM dgn_runs WHERE run_id=$1",vec![Parameter::Id(run_id),Parameter::Text(name.into())]).await?;
                    (tx,_) = query(tx,"INSERT INTO dgn_run_nodes(run_id,node_key,status,writes) VALUES($1,$2,'pending',FALSE)",vec![Parameter::Id(run_id),Parameter::Text(name.into())]).await?;
                }
                SchedulerState::new(host).with_placement_timeout(Some("6h"))?.admit_node((tx,leader),&NodeAttempt{run_id,claim_id,node_key:"orders",attempt:1,session_id}).await
            }).await.expect("admit");
            let audit = owner();
            let expires = Utc::now() + Duration::hours(1);
            let worker = issue_token(
                store,
                &audit,
                CredentialScope::Run { run_id, claim_id },
                expires,
            )
            .await
            .expect("worker token");
            let location = issue_token(
                store,
                &audit,
                CredentialScope::Location { location_id },
                expires,
            )
            .await
            .expect("location token");
            let api = start_api_with_authentication(store, Default::default()).await;
            let client = client_builder().build().expect("client");
            let read = |id| {
                client
                    .get(format!("{}/api/runs/{id}/leases", api.url))
                    .header("x-sqlbuild-version", "0.0.0-test")
            };
            assert_eq!(
                read(run_id).send().await.expect("lease request").status(),
                401
            );
            assert_eq!(
                read(run_id)
                    .bearer_auth(&location.bearer)
                    .send()
                    .await
                    .expect("lease request")
                    .status(),
                403
            );
            assert_eq!(
                read(Uuid::now_v7())
                    .bearer_auth(&worker.bearer)
                    .send()
                    .await
                    .expect("lease request")
                    .status(),
                403
            );
            let leases: Value = read(run_id)
                .bearer_auth(&worker.bearer)
                .send()
                .await
                .expect("lease request")
                .json()
                .await
                .expect("lease response");
            assert_eq!(
                leases[0]["amount_microunits"], test_case.expected_amount,
                "{}",
                test_case.description
            );
            assert_eq!(leases[0].as_object().expect("lease").len(), 7);
            let lease_id: Uuid =
                serde_json::from_value(leases[0]["lease_id"].clone()).expect("lease UUID");
            let history = || {
                write(store, move |tx| async move {
                    let scope = RunRecallScope::of_invocations(vec![format!("scheduler/{run_id}")]);
                    AssetRunHost::run_events(tx, &scope, (0, 100, &[])).await
                })
            };
            let events = history().await.expect("run events");
            assert_eq!(events[0].lease_id, Some(lease_id));
            assert_eq!(events[0].host_id, Some(host));
            assert_eq!(events[0].memory_bytes, Some(4 << 30));
            let attempt = |node_key| NodeAttempt {
                run_id,
                claim_id,
                node_key,
                attempt: 1,
                session_id,
            };
            let place = |key, limit| {
                write(store, move |tx| async move {
                    SchedulerState::new(host)
                        .with_placement_timeout(limit)?
                        .admit_node((tx, leader), &attempt(key))
                        .await
                })
            };
            let (a, b) = tokio::join!(place("products", None), place("customers", None));
            let mut contenders = [
                ("products", a.expect("products")),
                ("customers", b.expect("customers")),
            ];
            contenders.sort_by_key(|(_, result)| matches!(result, Admission::Waiting(_)));
            let [
                (first, Admission::Granted(_, held)),
                (second, Admission::Waiting(_)),
            ] = contenders
            else {
                panic!("only one node fits alongside orders")
            };
            let mut notifications = Vec::new();
            for _ in 0..2 {
                notifications.push(
                    write(store, |tx| async move {
                        let (tx, result) = SchedulerState::new(host)
                            .with_placement_timeout(Some("1s"))?
                            .admit_node((tx, leader), &attempt("support"))
                            .await?;
                        assert!(matches!(result, Admission::Waiting(_)));
                        let changed = tx.changes.0.contains(&Change::Run(run_id).into());
                        Ok((tx, changed))
                    })
                    .await
                    .expect("busy"),
                );
            }
            with_database_clock(Utc::now() + Duration::seconds(2), async {
                assert!(matches!(
                    place("support", Some("1s")).await.expect("limit"),
                    Admission::TimedOut
                ));
                assert!(place("support", None).await.is_err());
                assert!(matches!(
                    place(second, None).await.expect("unlimited"),
                    Admission::Waiting(_)
                ));
            })
            .await;
            let release = |key, id, outcome| {
                write(store, move |tx| async move {
                    Ok((
                        LeaseUpdate::Finished(outcome)
                            .apply((tx, leader), &attempt(key), id)
                            .await?,
                        (),
                    ))
                })
            };
            release(first, held[0].lease_id, RunOutcome::Success)
                .await
                .expect("success");
            assert!(
                release(first, held[0].lease_id, RunOutcome::Success)
                    .await
                    .is_err()
            );
            let Admission::Granted(_, second_held) = place(second, None).await.expect("free")
            else {
                panic!("capacity returned")
            };
            release(second, second_held[0].lease_id, RunOutcome::Failed)
                .await
                .expect("failed");
            let Admission::Granted(_, third) = place("inventory", None).await.expect("returned")
            else {
                panic!("capacity returned")
            };
            assert!(matches!(
                place("shipments", None).await.expect("busy"),
                Admission::Waiting(_)
            ));
            advertise(store, (host, Some(session_id)), &[])
                .await
                .expect("worker no longer advertises CPU");
            assert!(matches!(
                place("shipments", None).await.expect("lost capacity"),
                Admission::Unplaceable
            ));
            assert!(place("shipments", None).await.is_err());
            release("inventory", third[0].lease_id, RunOutcome::Cancelled)
                .await
                .expect("cancelled");
            let log = history().await.expect("history");
            assert!(log.iter().any(|e| {
                e.node_key.as_deref() == Some("shipments")
                    && e.message
                        .as_deref()
                        .is_some_and(|s| s.contains("no live worker"))
                    && e.outcome.as_deref() == Some("failed")
            }));
            assert!(
                log.iter()
                    .any(|e| e.message.as_deref() == Some("placement_timeout")
                        && e.outcome.as_deref() == Some("failed"))
            );
            assert_eq!(
                log.iter()
                    .filter(|e| e.event_type == "node_resource_released")
                    .map(|e| e.reason.as_deref())
                    .collect::<Vec<_>>(),
                [Some("success"), Some("failed"), Some("cancelled")]
            );
            let update = |change: LeaseUpdate| {
                write(store, move |tx| async move {
                    let node = NodeAttempt {
                        run_id,
                        claim_id,
                        node_key: "orders",
                        attempt: 1,
                        session_id,
                    };
                    Ok((change.apply((tx, leader), &node, lease_id).await?, ()))
                })
            };
            update(LeaseUpdate::Renew).await.expect("current claim");
            write(store, |tx| async move {
                query(
                    tx,
                    "UPDATE dgn_runs SET worker_instance=$1 WHERE run_id=$2",
                    vec![Parameter::Id(Uuid::now_v7()), Parameter::Id(run_id)],
                )
                .await
            })
            .await
            .expect("replace claim");
            assert_eq!(
                read(run_id)
                    .bearer_auth(&worker.bearer)
                    .send()
                    .await
                    .expect("lease request")
                    .status(),
                401
            );
            assert!(update(LeaseUpdate::Renew).await.is_err());
            assert!(
                update(LeaseUpdate::Finished(RunOutcome::Success))
                    .await
                    .is_err()
            );
            assert!(update(LeaseUpdate::Fenced).await.is_err());
            with_database_clock(Utc::now() + Duration::minutes(1), async {
                assert!(advertise(store, (host, None), &[]).await.is_err());
                let next = acquire_lease(store, (host, None))
                    .await
                    .expect("acquire")
                    .expect("new epoch");
                assert!(update(LeaseUpdate::Fenced).await.is_err());
                let current = &next;
                let fence = || {
                    write(store, move |tx| async move {
                        let node = NodeAttempt {
                            run_id,
                            claim_id,
                            node_key: "orders",
                            attempt: 1,
                            session_id,
                        };
                        Ok((
                            LeaseUpdate::Fenced
                                .apply((tx, current), &node, lease_id)
                                .await?,
                            (),
                        ))
                    })
                };
                fence().await.expect("old tree stopped");
                assert!(fence().await.is_err());
                advertise(store, (host, None), &[])
                    .await
                    .expect("host can rejoin");
                write(store, |tx| async move {
                    query(tx, "UPDATE dgn_runs SET worker_instance=$1 WHERE run_id=$2",
                        vec![Parameter::Id(claim_id),Parameter::Id(run_id)]).await
                }).await.expect("restore original claim for final report");
                let claim = AssetClaim {
                    claim_id,
                    request: serde_json::from_value(serde_json::json!({
                        "run_id":run_id,"location_id":location_id,"target":"orders",
                        "snapshot_id":Uuid::now_v7(),"job_key":"orders_job",
                        "selection":["orders","products","customers","support","inventory","shipments"],
                        "write_set":[],"settings":{},"job_concurrency_limits":{}
                    })).expect("request"),
                };
                let mut outcomes = std::collections::BTreeMap::from([
                    ("orders".into(), RunOutcome::Failed), (first.into(), RunOutcome::Success),
                    (second.into(), RunOutcome::Failed), ("support".into(), RunOutcome::Success),
                    ("inventory".into(), RunOutcome::Skipped), ("shipments".into(), RunOutcome::Failed),
                ]);
                assert!(claim.progress((store,current),Some(RunOutcome::Failed),"",&outcomes).await.is_err());
                outcomes.insert("support".into(), RunOutcome::Failed);
                claim.progress((store,current),Some(RunOutcome::Failed),"",&outcomes).await.expect("replay placement failures");
                let log = history().await.expect("terminal events");
                assert_eq!(log.iter().filter(|e| e.message.as_deref()==Some("placement_timeout")).count(),1);
                assert!(log.iter().any(|e| e.node_key.as_deref()==Some(first) && e.outcome.as_deref()==Some("success")));
                assert_eq!(notifications, [true, false]);
            })
            .await;
            let expired = rows(store,"SELECT event_type FROM dgn_lifecycle_event_log WHERE run_id=$1 AND event_type='node_resource_expired'",vec![Parameter::Text(run_id.to_string())]).await;
            assert_eq!(expired.as_array().expect("expiry events").len(), 1);
            stop_api(api).await;
            close_test_store(fixture).await;
        });
    }
}
