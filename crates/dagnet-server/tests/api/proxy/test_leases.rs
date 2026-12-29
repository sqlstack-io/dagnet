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
    models::{NodeAttempt, Unit},
};
use dagnet_server::runs::models::RunOutcome;
use dagnet_server::scheduler::models::{LeaseUpdate, SchedulerState};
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
            write(store, |mut tx| async move {
                let body = compress(br#"{"definition":{"resources":{"cpu":2}}}"#)?;
                (tx,_) = query(tx,"INSERT INTO dgn_node_definitions(node_hash,body) VALUES('orders',$1)",vec![Parameter::Bytes(body)]).await?;
                (tx,_) = query(tx,"INSERT INTO dgn_snapshot_nodes(snapshot_id,node_key,node_kind,node_hash) SELECT snapshot_id,'orders','asset','orders' FROM dgn_runs WHERE run_id=$1",vec![Parameter::Id(run_id)]).await?;
                (tx,_) = query(tx,"INSERT INTO dgn_run_nodes(run_id,node_key,status,writes) VALUES($1,'orders','pending',FALSE)",vec![Parameter::Id(run_id)]).await?;
                SchedulerState::new(host).with_placement_timeout(Some("1m"))?.admit_node(tx,&NodeAttempt{run_id,claim_id,node_key:"orders",attempt:1,session_id}).await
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
            let events = rows(store,"SELECT CAST(payload_json AS TEXT) AS body FROM dgn_lifecycle_event_log WHERE run_id=$1 AND event_type='node_resource_leased'",vec![Parameter::Text(run_id.to_string())]).await;
            let event: Value =
                serde_json::from_str(events[0]["body"].as_str().expect("event text"))
                    .expect("event JSON");
            assert_eq!(event["lease_id"], leases[0]["lease_id"]);
            assert_eq!(event["host_id"], host.to_string());
            let lease_id: Uuid =
                serde_json::from_value(leases[0]["lease_id"].clone()).expect("lease UUID");
            let update = |change: LeaseUpdate| {
                write(store, move |tx| async move {
                    let node = NodeAttempt {
                        run_id,
                        claim_id,
                        node_key: "orders",
                        attempt: 1,
                        session_id,
                    };
                    Ok((change.apply(tx, &node, lease_id).await?, ()))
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
                update(LeaseUpdate::Fenced).await.expect("old tree stopped");
                assert!(update(LeaseUpdate::Fenced).await.is_err());
                advertise(store, (host, None), &[])
                    .await
                    .expect("host can rejoin");
            })
            .await;
            let expired = rows(store,"SELECT event_type FROM dgn_lifecycle_event_log WHERE run_id=$1 AND event_type='node_resource_expired'",vec![Parameter::Text(run_id.to_string())]).await;
            assert_eq!(expired.as_array().expect("expiry events").len(), 1);
            stop_api(api).await;
            close_test_store(fixture).await;
        });
    }
}
