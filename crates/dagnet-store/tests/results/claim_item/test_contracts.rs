#[path = "test_types.rs"]
mod test_types;
use crate::item_claims::test_types::ItemClaimTestCase;
use crate::store_helpers::{close_test_store, migrate_store, open_test_store, run};
use crate::store_test_types::Backend;
use chrono::TimeDelta;
use dagnet_store::results::main::{
    claim_item::claim_item, finish_item::finish_item, require_item::require_item,
};
use dagnet_store::store::main::{query::query, write::write};
use dagnet_store::store::models::Parameter as P;
use uuid::Uuid;

#[test]
fn given_competing_workers_when_an_item_is_reclaimed_then_only_the_new_owner_can_finish() {
    let test_cases = [
        ItemClaimTestCase {
            description: "SQLite",
            backend: Backend::Sqlite,
            expected_events: 4,
        },
        ItemClaimTestCase {
            description: "PostgreSQL",
            backend: Backend::Postgres,
            expected_events: 4,
        },
    ];
    for test_case in test_cases {
        run(async {
            let Some(fixture) = open_test_store(test_case.backend).await else {
                return;
            };
            let store = &fixture.store;
            migrate_store(store).await.expect("migrate");
            let run_id = Uuid::now_v7();
            let sessions = [Uuid::now_v7(), Uuid::now_v7()];
            let expires = write(store, |mut tx| async move {
                let now = tx.now;
                let expires = now + TimeDelta::minutes(5);
                for session in sessions {
                    (tx, _) = query(tx, "INSERT INTO dgn_sandbox_worker_sessions(session_id,host_id,enforcement,last_seen_at,expires_at) VALUES ($1,$1,'admission',$2,$3)", vec![P::Id(session),P::Time(now),P::Time(expires)]).await?;
                }
                (tx, _) = query(tx, "INSERT INTO dgn_locations(location_id,name,created_by,created_at) VALUES ($1,'orders','admin',$2)", vec![P::Id(Uuid::now_v7()), P::Time(now)]).await?;
                (tx, _) = query(tx, "INSERT INTO dgn_snapshots(snapshot_id,location_id,target,generation,git_dirty,environment_hash,dgn_version,manifest_digest,published_at) SELECT $1,location_id,'local',1,FALSE,'env','1','digest',created_at FROM dgn_locations", vec![P::Id(Uuid::now_v7())]).await?;
                (tx, _) = query(tx, "INSERT INTO dgn_runs(run_id,location_id,target,snapshot_id,kind,origin,root_run_id,requested_by,selection_json,request_json,write_set_digest,status,queued_at,node_counts_json,last_event_storage_id) SELECT $1,location_id,target,snapshot_id,'job','manual',$1,'admin','[]','{}','digest','running',published_at,'{}',1 FROM dgn_snapshots", vec![P::Id(run_id)]).await?;
                (tx, _) = query(tx, "INSERT INTO dgn_run_nodes(run_id,node_key,status,writes) VALUES ($1,'orders[37]','pending',TRUE), ($1,'orders[38]','pending',TRUE)", vec![P::Id(run_id)]).await?;
                Ok((tx,expires))
            }).await.expect("run and sessions");
            let reserve = |key, session| {
                write(store, move |tx| {
                    claim_item(tx, (run_id, key), (session, expires), 1)
                })
            };
            let (left, right) = tokio::join!(
                reserve("orders[37]", sessions[0]),
                reserve("orders[37]", sessions[1])
            );
            let owner = left
                .expect("first")
                .xor(right.expect("second"))
                .expect("one winner");
            let other = sessions
                .into_iter()
                .find(|id| *id != owner.worker_session_id)
                .expect("other worker");
            assert!(
                reserve("orders[38]", other)
                    .await
                    .expect("occupied")
                    .is_none()
            );
            write(store, |tx| async {
                let now = tx.now;
                query(
                    tx,
                    "UPDATE dgn_sandbox_worker_sessions SET expires_at=$1 WHERE session_id=$2",
                    vec![P::Time(now), P::Id(owner.worker_session_id)],
                )
                .await
            })
            .await
            .expect("lose worker");
            let next = reserve("orders[37]", other)
                .await
                .expect("retry")
                .expect("new owner");
            assert!(
                write(store, |tx| async {
                    Ok((require_item(tx, &owner).await?, ()))
                })
                .await
                .is_err()
            );
            assert!(
                write(store, |tx| async {
                    Ok((finish_item(tx, &owner, true).await?, ()))
                })
                .await
                .is_err()
            );
            write(store, |tx| async {
                Ok((finish_item(tx, &next, true).await?, ()))
            })
            .await
            .expect("finish");
            assert!(
                reserve("orders[37]", other)
                    .await
                    .expect("completed")
                    .is_none()
            );
            let sibling = reserve("orders[38]", other)
                .await
                .expect("released")
                .expect("sibling");
            let rows = write(store, |tx| async move {
                let now = tx.now;
                let (tx, _) = query(tx,"UPDATE dgn_runs SET cancel_requested_at=$1",vec![P::Time(now)]).await?;
                query(tx,"SELECT attempt,event_kind,outcome FROM dgn_node_attempts WHERE node_key='orders[37]' ORDER BY attempt,event_kind",vec![]).await
            }).await.expect("cancel and inspect");
            assert_eq!(
                rows.len(),
                test_case.expected_events,
                "{}",
                test_case.description
            );
            assert_eq!(rows[1]["outcome"], "expired");
            assert_eq!(rows[3]["outcome"], "success");
            assert!(
                write(store, |tx| async {
                    Ok((finish_item(tx, &sibling, true).await?, ()))
                })
                .await
                .is_err()
            );
            close_test_store(fixture).await;
        });
    }
}
