//! Trigger history on a target includes the newest ticks of each live schedule.
use crate::store_helpers::{close_test_store, migrate_store, open_test_store, run};
use crate::store_test_types::Backend;
use crate::test_types::HistoryTestCase;
use chrono::{DateTime, Utc};
use dagnet_control::scheduler::main::{
    acquire_lease::acquire_lease, entering::entering, list_ticks::list_ticks, reporting::reporting,
    target_ticks_in::target_ticks_in,
};
use dagnet_control::scheduler::models::SchedulerProgress;
use dagnet_store::store::{
    main::{begin::begin, commit::commit, query::query},
    models::{Parameter, TransactionMode},
};
use uuid::Uuid;

#[test]
fn given_concurrent_schedules_when_reading_ticks_then_limits_apply_per_active_trigger() {
    let test_cases = [
        HistoryTestCase {
            description: "SQLite",
            backend: Backend::Sqlite,
            expected_seconds: [6, 5, 2],
        },
        HistoryTestCase {
            description: "PostgreSQL",
            backend: Backend::Postgres,
            expected_seconds: [6, 5, 2],
        },
    ];
    for test_case in test_cases {
        run(async {
            let Some(fixture) = open_test_store(test_case.backend).await else {
                return;
            };
            let store = &fixture.store;
            migrate_store(store).await.expect("migrate");
            let location = Uuid::now_v7();
            let snapshot = Uuid::now_v7();
            let lease = acquire_lease(store, (Uuid::now_v7(), None))
                .await
                .expect("lease")
                .expect("leader");
            let (sender, watchdog) =
                tokio::sync::watch::channel(SchedulerProgress::new("starting", None));
            reporting(sender, async {
                entering("reading ticks", Some(&lease));
            })
            .await;
            assert_eq!(
                watchdog.borrow().lease.as_ref().map(|l| l.holder),
                Some(lease.holder)
            );
            let tx = begin(store, TransactionMode::Write).await.expect("write");
            let (tx,_)=query(tx,"INSERT INTO dgn_locations(location_id,name,created_by,created_at) VALUES ($1,'orders','admin',$2)",vec![Parameter::Id(location),Parameter::Time(Utc::now())]).await.expect("location");
            let (mut tx,_)=query(tx,"INSERT INTO dgn_snapshots (snapshot_id,location_id,target,generation,git_dirty,environment_hash,dgn_version,manifest_digest,published_at) VALUES ($1,$2,'orders',1,false,'env','1','manifest',$3)",vec![Parameter::Id(snapshot),Parameter::Id(location),Parameter::Time(Utc::now())]).await.expect("snapshot");
            let first = Uuid::now_v7();
            for (trigger, target, removed, times) in [
                (first, "orders", None, [6, 3, 5]),
                (Uuid::now_v7(), "orders", None, [0, 2, 1]),
                (Uuid::now_v7(), "orders", Some(snapshot), [9, 8, 7]),
                (Uuid::now_v7(), "products", None, [10, 11, 12]),
            ] {
                (tx,_)=query(tx,"INSERT INTO dgn_triggers(trigger_id,location_id,target,kind,name,definition_json,snapshot_id,removed_in_snapshot_id) VALUES ($1,$2,$3,'schedule',$4,'{}',$5,$6)",vec![Parameter::Id(trigger),Parameter::Id(location),Parameter::Text(target.into()),Parameter::Text(trigger.to_string()),Parameter::Id(snapshot),Parameter::OptionalId(removed)]).await.expect("trigger");
                for second in times {
                    (tx,_)=query(tx,"INSERT INTO dgn_ticks(tick_id,trigger_id,scheduled_for,evaluated_at,epoch,outcome) VALUES ($1,$2,$3,$3,$4,'covered')",vec![Parameter::Id(Uuid::now_v7()),Parameter::Id(trigger),Parameter::Time(DateTime::from_timestamp(second,0).expect("time")),Parameter::Integer(lease.epoch)]).await.expect("tick");
                }
            }
            commit(tx).await.expect("commit");
            let tx = begin(store, TransactionMode::Read).await.expect("read");
            let (tx, ticks) = target_ticks_in(
                tx,
                (location, "orders"),
                (DateTime::from_timestamp(2, 0).expect("since"), 2),
            )
            .await
            .expect("target history");
            commit(tx).await.expect("finish");
            assert_eq!(
                ticks
                    .iter()
                    .map(|tick| tick.scheduled_for.timestamp())
                    .collect::<Vec<_>>(),
                test_case.expected_seconds,
                "{}",
                test_case.description
            );
            let single = list_ticks(store, first, 2).await.expect("one trigger");
            assert_eq!(
                single.iter().map(|tick| tick.tick_id).collect::<Vec<_>>(),
                [ticks[0].tick_id, ticks[1].tick_id]
            );
            close_test_store(fixture).await;
        });
    }
}
