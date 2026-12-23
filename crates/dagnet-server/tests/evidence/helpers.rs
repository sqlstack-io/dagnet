use crate::store_helpers::{HOST, migrate_store};
use dagnet_server::evidence::main::runs_invocations::runs_invocations;
use dagnet_server::runs::main::claims::claim_id::claim_id;
use dagnet_store::store::main::begin::begin;
use dagnet_store::store::main::commit::commit;
use dagnet_store::store::main::open_store_with::open_store_with;
use dagnet_store::store::main::query::query;
use dagnet_store::store::models::{ControlStore, Parameter, StoreHost, TransactionMode};
use std::collections::BTreeMap;
use std::time::{Duration, Instant};
use uuid::Uuid;

const TIMED_ROUNDS: usize = 5;
const INSERT_EVENTS: &str = "INSERT INTO {prefix}lifecycle_event_log (event_id, schema_version, \
    producer, event_type, occurred_at, received_at, invocation_id, payload_json, content_digest)";
const SEEDED_AT: &str = "2026-12-23T00:00:00Z";

/// A store, which may hold its writer past the budget while seeding, holding a scheduler invocation for every listed run, a `run_claimed` event for every second one, and in the heavy case `extra` more events per scheduler and `unrelated` claims of other runs.
pub(crate) async fn seeded_store(
    run_ids: &[Uuid],
    (extra, unrelated): (u32, u32),
) -> (ControlStore, tempfile::TempDir) {
    let directory = tempfile::tempdir().expect("directory");
    let store = open_store_with(
        directory
            .path()
            .join("control.sqlite3")
            .to_str()
            .expect("path"),
        StoreHost {
            stop_over_budget: |_| false,
            ..HOST
        },
    )
    .await
    .expect("store");
    migrate_store(&store).await.expect("migrate");
    let mut parameters: Vec<Parameter> = Vec::with_capacity(run_ids.len() * 4);
    for (index, run_id) in run_ids.iter().enumerate() {
        let scheduler = format!("scheduler/{run_id}");
        let claim = claim_id(*run_id).to_string();
        let first_event = [
            (format!("{scheduler}/queued"), "run_queued", "{}".to_owned()),
            (
                claim.clone(),
                "run_claimed",
                serde_json::json!({"claim": {"claim_id": claim}}).to_string(),
            ),
        ][usize::from(index % 2 == 0)]
        .clone();
        parameters.extend([
            Parameter::Text(first_event.0),
            Parameter::Text(first_event.1.into()),
            Parameter::Text(scheduler),
            Parameter::Text(first_event.2),
        ]);
    }
    let rows: Vec<String> = (0..run_ids.len())
        .map(|row| {
            format!(
                "(${}, 1, 'scheduler', ${}, '{SEEDED_AT}', '{SEEDED_AT}', ${}, ${}, 'x')",
                row * 4 + 1,
                row * 4 + 2,
                row * 4 + 3,
                row * 4 + 4
            )
        })
        .collect();
    let transaction = begin(&store, TransactionMode::Write).await.expect("begin");
    let (transaction, _) = query(
        transaction,
        &format!("{INSERT_EVENTS} VALUES {}", rows.join(", ")),
        parameters,
    )
    .await
    .expect("listed runs' events");
    let (transaction, _) = query(
        transaction,
        &format!(
            "{INSERT_EVENTS} WITH RECURSIVE n(i) AS (SELECT 1 WHERE {extra} > 0 UNION ALL \
             SELECT i + 1 FROM n WHERE i < {extra}) SELECT e.invocation_id || '/' || n.i, 1, \
             'scheduler', 'node_queued', '{SEEDED_AT}', '{SEEDED_AT}', e.invocation_id, '{{}}', 'x' \
             FROM {{prefix}}lifecycle_event_log e CROSS JOIN n"
        ),
        vec![],
    )
    .await
    .expect("scheduler events");
    let (transaction, _) = query(
        transaction,
        &format!(
            "{INSERT_EVENTS} WITH RECURSIVE n(i) AS (SELECT 1 WHERE {unrelated} > 0 UNION ALL \
             SELECT i + 1 FROM n WHERE i < {unrelated}) SELECT 'other-claim-' || i, 1, 'scheduler', \
             'run_claimed', '{SEEDED_AT}', '{SEEDED_AT}', 'scheduler/other-' || i, '{{}}', 'x' FROM n"
        ),
        vec![],
    )
    .await
    .expect("other runs' claims");
    commit(transaction).await.expect("seed");
    (store, directory)
}

/// The listed runs' namespaces.
pub(crate) async fn listed(store: &ControlStore, run_ids: &[Uuid]) -> BTreeMap<Uuid, Vec<String>> {
    let transaction = begin(store, TransactionMode::Read).await.expect("begin");
    let (transaction, namespaces) = runs_invocations(transaction, run_ids)
        .await
        .expect("runs' invocations");
    commit(transaction).await.expect("commit");
    namespaces
}

/// The fastest of several listings, so a slow scheduling slice does not count.
pub(crate) async fn fastest(store: &ControlStore, run_ids: &[Uuid]) -> Duration {
    let mut fastest = Duration::MAX;
    for _ in 0..TIMED_ROUNDS {
        let started = Instant::now();
        listed(store, run_ids).await;
        fastest = fastest.min(started.elapsed());
    }
    fastest
}
