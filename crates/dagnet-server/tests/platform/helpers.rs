//! Runs and scheduler events seeded straight into the control store, and what retention leaves of them.

use crate::location_helpers::create_location;
use crate::platform::test_types::{SeededEvent, SeededRow, SeededRun};
use chrono::TimeDelta;
use dagnet_store::store::main::query::query;
use dagnet_store::store::main::write::write;
use dagnet_store::store::models::{ControlStore, Parameter};
use std::collections::{BTreeMap, BTreeSet};
use uuid::Uuid;

/// Seeds `runs` in order, so a run's parent or retried run comes before it, each with one node and one node log, recording the node's success where a run says so, then `events`; returns each label's run ID or event ID.
pub(crate) async fn seed(
    store: &ControlStore,
    runs: &[SeededRun],
    events: &[SeededEvent],
) -> BTreeMap<&'static str, String> {
    let location_id = create_location(store, "orders", "tester")
        .await
        .expect("location");
    let snapshot_id = Uuid::now_v7();
    let mut ids: BTreeMap<&'static str, Uuid> = BTreeMap::new();
    for run in runs {
        ids.insert(run.label, Uuid::now_v7());
    }
    let id = |label: Option<&'static str>| label.map(|label| ids[label]);
    let seeded: Vec<SeededRow> = runs
        .iter()
        .map(|run| {
            (
                ids[run.label],
                run.ended_days_ago.map(TimeDelta::days),
                id(run.parent),
                id(run.rerun_of),
                run.output_stored,
            )
        })
        .collect();
    let logged: Vec<(Uuid, TimeDelta, &'static str, Option<Uuid>)> = events
        .iter()
        .map(|event| {
            (
                Uuid::now_v7(),
                TimeDelta::days(event.days_ago),
                event.producer,
                id(event.run),
            )
        })
        .collect();
    let decided: Vec<(Uuid, i64)> = runs
        .iter()
        .filter_map(|run| Some((ids[run.label], run.finished_storage_id?)))
        .collect();
    let event_ids: Vec<Uuid> = logged.iter().map(|(event_id, ..)| *event_id).collect();
    write(store, move |transaction| {
        let seeded = seeded.clone();
        let logged = logged.clone();
        let decided = decided.clone();
        async move {
            let now = transaction.now;
            let (mut transaction, _) = query(
                transaction,
                "INSERT INTO {prefix}snapshots (snapshot_id, location_id, target, generation, git_dirty, \
                 environment_hash, {prefix}version, manifest_digest, published_at) \
                 VALUES ($1, $2, 'local', 1, $3, 'e', '0', 'm', $4)",
                vec![
                    Parameter::Id(snapshot_id),
                    Parameter::Id(location_id),
                    Parameter::Boolean(false),
                    Parameter::Time(now),
                ],
            )
            .await?;
            for (run_id, ended, parent, rerun_of, output_stored) in seeded {
                let at = now - ended.unwrap_or(TimeDelta::days(100));
                (transaction, _) = query(
                    transaction,
                    "INSERT INTO {prefix}runs (run_id, location_id, target, snapshot_id, kind, origin, \
                     parent_run_id, root_run_id, rerun_of_run_id, requested_by, selection_json, request_json, \
                     write_set_digest, status, queued_at, ended_at, node_counts_json, last_event_storage_id) \
                     VALUES ($1, $2, 'local', $3, 'job', 'manual', $4, COALESCE($4, $1), $5, 'tester', $6, $6, \
                     'w', $7, $8, $9, $6, 0)",
                    vec![
                        Parameter::Id(run_id),
                        Parameter::Id(location_id),
                        Parameter::Id(snapshot_id),
                        Parameter::OptionalId(parent),
                        Parameter::OptionalId(rerun_of),
                        Parameter::Json(serde_json::json!({})),
                        Parameter::Text(ended.map_or("running", |_| "success").into()),
                        Parameter::Time(at),
                        Parameter::OptionalTime(ended.map(|_| at)),
                    ],
                )
                .await?;
                (transaction, _) = query(
                    transaction,
                    "INSERT INTO {prefix}run_nodes (run_id, node_key, status, writes) VALUES ($1, 'asset:orders', 'success', $2)",
                    vec![Parameter::Id(run_id), Parameter::Boolean(true)],
                )
                .await?;
                (transaction, _) = query(
                    transaction,
                    "INSERT INTO {prefix}run_node_logs (run_id, event_id, node_key, level, message, logged_at) \
                     VALUES ($1, $2, 'asset:orders', 'info', 'built', $3)",
                    vec![Parameter::Id(run_id), Parameter::Id(Uuid::now_v7()), Parameter::Time(at)],
                )
                .await?;
                let outputs: Vec<Uuid> = output_stored.then_some(run_id).into_iter().collect();
                for output in outputs {
                    (transaction, _) = query(
                        transaction,
                        "INSERT INTO {prefix}run_output (run_id, next_chunk, line_count, head_bytes, tail_bytes, \
                         stored_bytes, omitted_bytes, omitted_lines, dropped_bytes) VALUES ($1, 0, 0, 0, 0, 0, 0, 0, 0)",
                        vec![Parameter::Id(output)],
                    )
                    .await?;
                }
            }
            for (run_id, storage_id) in decided {
                (transaction, _) = query(
                    transaction,
                    "UPDATE {prefix}run_nodes SET finished_storage_id=$2 WHERE run_id=$1",
                    vec![Parameter::Id(run_id), Parameter::Integer(storage_id)],
                )
                .await?;
            }
            for (event_id, ago, producer, run) in logged {
                (transaction, _) = query(
                    transaction,
                    "INSERT INTO {prefix}lifecycle_event_log(event_id,schema_version,producer,event_type,occurred_at,received_at,invocation_id,run_id,payload_json,content_digest) \
                     VALUES($1,1,$2,'tick_evaluated',$3,$3,'scheduler',$4,'{}','digest')",
                    vec![
                        Parameter::Text(event_id.to_string()),
                        Parameter::Text(producer.into()),
                        Parameter::Time(now - ago),
                        Parameter::OptionalText(run.map(|run| run.to_string())),
                    ],
                )
                .await?;
            }
            Ok((transaction, ()))
        }
    })
    .await
    .expect("seed runs and events");
    ids.into_iter()
        .map(|(label, id)| (label, id.to_string()))
        .chain(
            events
                .iter()
                .map(|event| event.label)
                .zip(event_ids.iter().map(Uuid::to_string)),
        )
        .collect()
}

/// The IDs still stored: runs, the runs that still have nodes or node logs, and events.
pub(crate) async fn remaining(store: &ControlStore) -> [BTreeSet<String>; 4] {
    let reads = [
        "SELECT CAST(run_id AS TEXT) AS id FROM {prefix}runs",
        "SELECT CAST(run_id AS TEXT) AS id FROM {prefix}run_nodes",
        "SELECT CAST(run_id AS TEXT) AS id FROM {prefix}run_node_logs",
        "SELECT event_id AS id FROM {prefix}lifecycle_event_log",
    ];
    write(store, move |mut transaction| async move {
        let mut found: [BTreeSet<String>; 4] = Default::default();
        for (read, ids) in reads.iter().zip(found.iter_mut()) {
            let rows;
            (transaction, rows) = query(transaction, read, Vec::new()).await?;
            ids.extend(
                rows.iter()
                    .filter_map(|row| Some(row.get("id")?.as_str()?.to_owned())),
            );
        }
        Ok((transaction, found))
    })
    .await
    .expect("read what retention left")
}

/// The store's installation ID.
pub(crate) async fn installation(store: &ControlStore) -> Uuid {
    let (transaction, rows) = query(
        dagnet_store::store::main::begin::begin(
            store,
            dagnet_store::store::models::TransactionMode::Read,
        )
        .await
        .expect("begin"),
        "SELECT installation_id FROM {prefix}installation WHERE singleton=1",
        vec![],
    )
    .await
    .expect("installation");
    dagnet_store::store::main::commit::commit(transaction)
        .await
        .expect("commit");
    serde_json::from_value(rows[0]["installation_id"].clone()).expect("installation id")
}

/// Records `server`'s check-in in its own write.
pub(crate) async fn check_in(
    store: &ControlStore,
    installation_id: Uuid,
    server: &dagnet_server::health::models::ServerHealth,
    scheduler: bool,
) {
    write(store, |transaction| async move {
        Ok((
            dagnet_server::platform::main::maintenance::server_heartbeat::server_heartbeat(
                transaction,
                installation_id,
                (server, scheduler),
            )
            .await?,
            (),
        ))
    })
    .await
    .expect("check in");
}

/// How many check-ins the store keeps.
pub(crate) async fn heartbeats(store: &ControlStore) -> i64 {
    let (transaction, rows) = query(
        dagnet_store::store::main::begin::begin(store, dagnet_store::store::models::TransactionMode::Read).await.expect("begin"),
        "SELECT COUNT(*) AS n FROM {prefix}lifecycle_event_log WHERE producer='platform' AND event_type='platform_heartbeat'",
        vec![],
    )
    .await
    .expect("count");
    dagnet_store::store::main::commit::commit(transaction)
        .await
        .expect("commit");
    rows[0]["n"].as_i64().expect("count")
}

/// The servers the problems read lists, by ID, with whether each runs the scheduler.
pub(crate) async fn listed(store: &ControlStore) -> Vec<(Uuid, Option<bool>, Option<String>)> {
    let (transaction, servers) = dagnet_server::events::main::recent_servers::recent_servers::<
        serde_json::Value,
        serde_json::Value,
    >(
        dagnet_store::store::main::begin::begin(
            store,
            dagnet_store::store::models::TransactionMode::Read,
        )
        .await
        .expect("begin"),
    )
    .await
    .expect("recent servers");
    dagnet_store::store::main::commit::commit(transaction)
        .await
        .expect("commit");
    servers
        .into_iter()
        .map(|s| (s.server_id, s.scheduler, s.version))
        .collect()
}

/// Add unrelated history, including recent events of both retained types, ahead of ten expired rows per type.
pub(crate) async fn seed_events(store: &ControlStore, first: i64, last: i64) {
    for (first, last) in [(first, last), (1, 10), (-10, -1)] {
        for start in (first..=last).step_by(10_000) {
            let end = (start + 9_999).min(last);
            let sql = format!(
                "WITH RECURSIVE n(i) AS (SELECT {start} UNION ALL SELECT i+1 FROM n WHERE i<{end}) \
                INSERT INTO {{event_log}} (event_id,schema_version,producer,event_type,occurred_at,received_at,payload_json,content_digest) \
                SELECT CAST(i AS TEXT),1,CASE WHEN i<0 OR (i>10 AND i%10=1) THEN 'scheduler' ELSE 'platform' END, \
                CASE WHEN i BETWEEN 1 AND 10 OR (i>10 AND i%10=0) THEN 'platform_heartbeat' ELSE 'notice' END, \
                CASE WHEN i<=10 THEN $1 ELSE $2 END,'2000-01-01','{{}}','x' FROM n"
            );
            write(store, |tx| async move {
                let times = vec![
                    Parameter::Time(tx.now - TimeDelta::days(100)),
                    Parameter::Time(tx.now + TimeDelta::days(1)),
                ];
                let (tx, _) = query(tx, &sql, times).await?;
                Ok((tx, ()))
            })
            .await
            .expect("seed events");
        }
    }
}
