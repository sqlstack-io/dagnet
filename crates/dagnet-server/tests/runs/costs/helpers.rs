//! What a run core step costs the store: the statements of its costliest writer turn, and what it stored.

use crate::runs::claims_helpers::{fake_request, queue_fake, report};
use crate::runs::groups_helpers::node_finished;
use crate::runs::helpers::TARGET;
use crate::runs::takeover_helpers::setup;
use crate::runs::test_types::{BatchTurnCost, FakeChange, FakeChangeRequest, FakeClaim, FakeHost};
use chrono::{DateTime, TimeDelta, Utc};
use dagnet_server::runs::constants::RUN_CHANGES_PER_TURN;
use dagnet_server::runs::main::execution::change_run_batch::change_run_batch;
use dagnet_server::runs::main::execution::claim_next_run::claim_next_run;
use dagnet_server::runs::models::{NodeOutcome, RunAuthority};
use dagnet_store::store::main::query::query;
use dagnet_store::store::main::write::write;
use dagnet_store::store::models::{ControlStore, Parameter};
use dagnet_store::store::testing::{WRITER_TURN, with_database_clock};
use std::cell::Cell;
use std::collections::BTreeMap;
use uuid::Uuid;

/// `future`'s result, with the statements of the costliest writer turn it ran.
async fn costliest_turn<T>(future: impl std::future::Future<Output = T>) -> (T, usize) {
    let counted = async {
        let value = Box::pin(future).await;
        (value, WRITER_TURN.with(Cell::get).most.0)
    };
    WRITER_TURN
        .scope(Cell::new(Default::default()), counted)
        .await
}

/// The key of the run's node at `index`.
fn wide_node(index: usize) -> String {
    format!("wide_{index:04}")
}

/// The worker holding `claim` reports nodes `from..from + count` as built, one change each.
fn node_results(claim: &FakeClaim, (from, count): (usize, usize)) -> Vec<FakeChangeRequest> {
    (from..from + count)
        .map(|index| FakeChangeRequest {
            event_id: Uuid::now_v7(),
            run_id: claim.request.run_id,
            claim_id: Some(claim.claim_id),
            change: node_finished(&wide_node(index), NodeOutcome::Success),
        })
        .collect()
}

/// The worker holding `claim` sends `changes` in one batch.
async fn send(store: &ControlStore, claim: &FakeClaim, changes: &[FakeChangeRequest]) -> Vec<bool> {
    let worker = RunAuthority::Worker {
        run_id: claim.request.run_id,
        claim_id: claim.claim_id,
    };
    change_run_batch::<FakeHost>(store, (worker, changes), None)
        .await
        .expect("batch")
}

/// The rows `sql` returns for the run `run`.
async fn run_rows(
    store: &ControlStore,
    sql: &'static str,
    run: Parameter,
) -> Vec<serde_json::Value> {
    write(store, move |transaction| async move {
        query(transaction, sql, vec![run]).await
    })
    .await
    .expect("read the run")
    .into_iter()
    .map(|row| serde_json::to_value(row).expect("row"))
    .collect()
}

/// The worker holding `claim` reports `count` node results after the first `from` in one batch, measured, then sends the same batch again.
async fn report_batch(
    store: &ControlStore,
    claim: &FakeClaim,
    (from, count): (usize, usize),
) -> BatchTurnCost {
    let changes = node_results(claim, (from, count));
    let (applied, statements) = costliest_turn(send(store, claim, &changes)).await;
    let again = send(store, claim, &changes).await;
    let built = run_rows(
        store,
        "SELECT COUNT(*) AS built FROM {prefix}run_nodes WHERE run_id=$1 AND status='success'",
        Parameter::Id(claim.request.run_id),
    )
    .await[0]["built"]
        .as_i64()
        .and_then(|built| usize::try_from(built).ok())
        .expect("a count");
    BatchTurnCost {
        statements_per_turn: statements,
        new_on_first: applied.into_iter().filter(|new| *new).count() == count,
        stored: built == from + count,
        new_on_retry: again.into_iter().filter(|new| *new).count(),
    }
}

/// While the store's clock stands still, the worker holding `claim` reports more node results after the first `from` than one writer turn applies, in one batch: whether the events it stored have strictly later times in the order they were sent.
async fn stamped_in_order(store: &ControlStore, claim: &FakeClaim, from: usize) -> bool {
    let count = RUN_CHANGES_PER_TURN + 5;
    let changes = node_results(claim, (from, count));
    with_database_clock(
        Utc::now() + TimeDelta::hours(1),
        send(store, claim, &changes),
    )
    .await;
    let times: Vec<DateTime<Utc>> = run_rows(
        store,
        "SELECT occurred_at FROM {prefix}lifecycle_event_log WHERE run_id=$1 ORDER BY storage_id",
        Parameter::Text(claim.request.run_id.to_string()),
    )
    .await
    .iter()
    .rev()
    .take(count)
    .map(|row| {
        DateTime::parse_from_rfc3339(row["occurred_at"].as_str().expect("a time"))
            .expect("an RFC 3339 time")
            .with_timezone(&Utc)
    })
    .collect();
    times.len() == count && times.windows(2).all(|pair| pair[0] > pair[1])
}

/// A run of enough nodes for `batches` and one more turn, claimed and started, its worker reporting each batch's node results in one batch: what each batch cost, and whether a batch longer than a turn keeps its times in order while the store's clock stands still.
pub(crate) async fn batch_turn_costs(
    store: &ControlStore,
    batches: (usize, usize),
) -> (BatchTurnCost, BatchTurnCost, bool) {
    let (lease, scope, _) = setup(store).await;
    let width = batches.0 + batches.1 + RUN_CHANGES_PER_TURN + 5;
    let nodes: Vec<String> = (0..width).map(wide_node).collect();
    let nodes: Vec<&str> = nodes.iter().map(String::as_str).collect();
    queue_fake(store, &[fake_request(scope, 1, 0, &nodes)]).await;
    let claim =
        claim_next_run::<FakeHost>(store, &lease, &BTreeMap::new(), Some((scope.0, TARGET)))
            .await
            .expect("claim")
            .expect("the run is claimable");
    report(store, &claim, FakeChange::Started).await;
    let few = report_batch(store, &claim, (0, batches.0)).await;
    let many = report_batch(store, &claim, (batches.0, batches.1)).await;
    let ordered = stamped_in_order(store, &claim, batches.0 + batches.1).await;
    (few, many, ordered)
}
