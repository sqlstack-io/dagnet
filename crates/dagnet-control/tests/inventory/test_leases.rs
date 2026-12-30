use chrono::{TimeDelta, Utc};
use dagnet_control::inventory::main::{admit::admit, advertise::advertise, withdraw::withdraw};
use dagnet_control::inventory::models::{Admission, NodeAttempt, Unit};
use dagnet_store::store::main::{compress::compress, query::query, write::write};
use dagnet_store::store::models::Parameter;
use dagnet_store::store::testing::{set_database_clock, with_database_clock};
use serde_json::json;
use uuid::Uuid;

use crate::store_helpers::{close_test_store, migrate_store, open_test_store, run};
use crate::store_test_types::Backend;
use crate::test_types::LeaseTestCase;

#[test]
fn given_a_whole_waiter_when_half_is_free_then_a_later_half_cannot_jump_the_queue() {
    let test_cases = [
        LeaseTestCase {
            description: "SQLite protects the whole waiter",
            backend: Backend::Sqlite,
            expected_share: 500_000,
        },
        LeaseTestCase {
            description: "PostgreSQL protects the whole waiter",
            backend: Backend::Postgres,
            expected_share: 500_000,
        },
    ];
    for test_case in test_cases {
        run(async {
            let Some(fixture) = open_test_store(test_case.backend).await else {
                return;
            };
            let store = &fixture.store;
            migrate_store(store).await.expect("migrate");
            let host = Uuid::now_v7();
            let unit = Unit {
                unit_id: "board".into(),
                kind: "gpu".into(),
                capacity_microunits: 1_000_000,
                divisible: true,
                memory_bytes: 16 << 30,
                live_free_bytes: Some(16 << 30),
                attributes: [("max_shares_per_gpu".into(), "2".into())].into(),
            };
            let start = Utc::now();
            with_database_clock(start, async {
                let session_id = advertise(store,(host,None),std::slice::from_ref(&unit)).await.expect("register");
                let run_id = Uuid::now_v7();
                let claim_id = Uuid::now_v7();
                write(store, |mut tx| async move {
                    let now = tx.now;
                    (tx,_) = query(tx,"INSERT INTO {prefix}locations(location_id,name,created_by,created_at) VALUES($1,'orders','test',$2)",vec![Parameter::Id(run_id),Parameter::Time(now)]).await?;
                    (tx,_) = query(tx,"INSERT INTO {prefix}snapshots(snapshot_id,location_id,target,generation,git_dirty,environment_hash,{prefix}version,manifest_digest,published_at) VALUES($1,$1,'local',1,FALSE,'e','0','m',$2)",vec![Parameter::Id(run_id),Parameter::Time(now)]).await?;
                    (tx,_) = query(tx,"INSERT INTO {prefix}runs(run_id,location_id,target,snapshot_id,kind,origin,root_run_id,requested_by,selection_json,request_json,write_set_digest,status,queued_at,node_counts_json,last_event_storage_id,worker_instance) VALUES($1,$1,'local',$1,'adhoc','manual',$1,'test','[]','{}','w','running',$2,'{}',0,$3)",vec![Parameter::Id(run_id),Parameter::Time(now),Parameter::Id(claim_id)]).await?;
                    for (key,gpu) in [("first",0.5),("whole",1.0),("later",0.25),("third",0.25)] {
                        let body = json!({"definition":{"resources":{"gpu":gpu,"gpu_memory":"4Gi"}}});
                        (tx,_) = query(tx,"INSERT INTO {prefix}node_definitions(node_hash,body) VALUES($1,$2)",vec![Parameter::Text(key.into()),Parameter::Bytes(compress(body.to_string().as_bytes())?)]).await?;
                        (tx,_) = query(tx,"INSERT INTO {prefix}snapshot_nodes(snapshot_id,node_key,node_kind,node_hash) VALUES($1,$2,'asset',$2)",vec![Parameter::Id(run_id),Parameter::Text(key.into())]).await?;
                        (tx,_) = query(tx,"INSERT INTO {prefix}run_nodes(run_id,node_key,status,writes) VALUES($1,$2,'pending',FALSE)",vec![Parameter::Id(run_id),Parameter::Text(key.into())]).await?;
                    }
                    Ok((tx,()))
                }).await.expect("snapshot and run");
                let request = |node_key, claim_id| write(store,move |tx|async move {
                    admit(tx,&NodeAttempt{run_id,claim_id,node_key,attempt:1,session_id},Some(TimeDelta::seconds(10))).await
                });
                assert!(request("first",Uuid::now_v7()).await.is_err());
                let Admission::Granted(owner,leases) = request("first",claim_id).await.expect("half") else {panic!("half fits")};
                assert_eq!(owner,host);
                assert_eq!(leases[0].amount_microunits,test_case.expected_share,"{}",test_case.description);
                assert_eq!(leases[0].memory_bytes,4<<30);
                set_database_clock(start+TimeDelta::seconds(1));
                assert!(matches!(request("whole",claim_id).await.expect("whole"),Admission::Waiting(_)));
                set_database_clock(start+TimeDelta::seconds(2));
                assert!(matches!(request("later",claim_id).await.expect("later"),Admission::Waiting(_)));
                // A waiter pinned to the first host cannot consume a second host's identically named GPU.
                let remote = Uuid::now_v7();
                let session = advertise(store,(remote,None),std::slice::from_ref(&unit)).await.expect("second host");
                let independent = write(store, |mut tx| async move {
                    let id = Uuid::now_v7();
                    (tx,_) = query(tx,"INSERT INTO {prefix}runs(run_id,location_id,target,snapshot_id,kind,origin,root_run_id,requested_by,selection_json,request_json,write_set_digest,status,queued_at,node_counts_json,last_event_storage_id,worker_instance,sandbox_worker_session_id) SELECT $1,location_id,target,snapshot_id,kind,origin,$1,requested_by,selection_json,request_json,write_set_digest,status,queued_at,node_counts_json,0,$1,$3 FROM {prefix}runs WHERE run_id=$2",vec![Parameter::Id(id),Parameter::Id(run_id),Parameter::Id(session)]).await?;
                    (tx,_) = query(tx,"INSERT INTO {prefix}run_nodes(run_id,node_key,status,writes) VALUES($1,'whole','pending',FALSE)",vec![Parameter::Id(id)]).await?;
                    admit(tx,&NodeAttempt{run_id:id,claim_id:id,node_key:"whole",attempt:1,session_id:session},None).await
                }).await.expect("other host admission");
                assert!(matches!(independent, Admission::Granted(owner, _) if owner == remote));
                set_database_clock(start+TimeDelta::seconds(11));
                assert!(matches!(request("whole",claim_id).await.expect("timeout"),Admission::TimedOut));
                assert!(matches!(request("later",claim_id).await.expect("released wait"),Admission::Granted(..)));
                // A quarter of the GPU and 8 GiB are free, but both client slots are taken.
                assert!(matches!(request("third",claim_id).await.expect("client limit"),Admission::Waiting(_)));
                let unlimited = || write(store,move |tx|async move {
                    admit(tx,&NodeAttempt{run_id,claim_id,node_key:"whole",attempt:2,session_id},None).await
                });
                let Admission::Waiting(since) = unlimited().await.expect("busy") else { panic!("must wait") };
                let pin = |session| write(store,move |tx|async move {
                    let (tx,_) = query(tx,"UPDATE {prefix}runs SET sandbox_worker_session_id=$1 WHERE run_id=$2",vec![Parameter::OptionalId(session),Parameter::Id(run_id)]).await?;
                    Ok((tx,()))
                });
                pin(Some(session_id)).await.expect("pin");
                assert!(matches!(unlimited().await.expect("busy pinned GPU"),Admission::Waiting(at) if at == since));
                withdraw(store,session_id).await.expect("withdraw");
                set_database_clock(start+TimeDelta::hours(7));
                let other = advertise(store,(Uuid::now_v7(),None),std::slice::from_ref(&unit)).await.expect("another capable host");
                let third = write(store,move |tx|async move {
                    admit(tx,&NodeAttempt{run_id,claim_id,node_key:"third",attempt:1,session_id},None).await
                }).await.expect("other GPU cannot serve pinned run");
                assert!(matches!(third,Admission::Unplaceable));
                pin(None).await.expect("unpin");
                assert!(matches!(unlimited().await.expect("built-in cannot borrow another GPU"),Admission::Unplaceable));
                withdraw(store,other).await.expect("last live host leaves");
                assert!(matches!(unlimited().await.expect("no capable host"),Admission::Unplaceable));
                let claimed = advertise(store,(Uuid::now_v7(),None),&[]).await.expect("unsized host");
                pin(Some(claimed)).await.expect("unsized claim");
                set_database_clock(start+TimeDelta::days(8));
                let protected = write(store,move |tx|async move {
                    let tx = dagnet_control::inventory::main::retire_session::retire_session(tx,None).await?;
                    query(tx,"SELECT session_id FROM {prefix}sandbox_worker_sessions WHERE session_id IN ($1,$2)",vec![Parameter::Id(session_id),Parameter::Id(claimed)]).await
                }).await.expect("retain lease-only and claim-only hosts");
                assert_eq!(protected.len(),2);
                assert!(advertise(store,(host,None),&[unit]).await.is_err());
            }).await;
            close_test_store(fixture).await;
        });
    }
}
