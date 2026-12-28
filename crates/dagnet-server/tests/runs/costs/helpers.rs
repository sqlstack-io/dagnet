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

/// The task process holding `claim` reports nodes `from..from + count` as built, one change each.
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

/// The task process holding `claim` sends `changes` in one batch.
async fn send(store: &ControlStore, claim: &FakeClaim, changes: &[FakeChangeRequest]) -> Vec<bool> {
    let task_process = RunAuthority::TaskProcess {
        run_id: claim.request.run_id,
        claim_id: claim.claim_id,
    };
    change_run_batch::<FakeHost>(store, (task_process, changes), None)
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

/// The task process holding `claim` reports `count` node results after the first `from` in one batch, measured, then sends the same batch again.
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

/// While the store's clock stands still, the task process holding `claim` reports more node results after the first `from` than one writer turn applies, in one batch: whether the events it stored have strictly later times in the order they were sent.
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

/// A run of enough nodes for `batches` and one more turn, claimed and started, its task process reporting each batch's node results in one batch: what each batch cost, and whether a batch longer than a turn keeps its times in order while the store's clock stands still.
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

/// Group run `group`'s members in `status`.
async fn members_in(store: &ControlStore, group: Uuid, status: &'static str) -> usize {
    write(store, move |transaction| async move {
        query(
            transaction,
            "SELECT COUNT(*) AS ended FROM {prefix}runs WHERE parent_run_id=$1 AND status=$2",
            vec![Parameter::Id(group), Parameter::Text(status.into())],
        )
        .await
    })
    .await
    .expect("count members")[0]["ended"]
        .as_i64()
        .and_then(|ended| usize::try_from(ended).ok())
        .expect("a count")
}

/// A group of a seed job and `members` jobs that each run after it and skip when it fails, admitted, then cancelled by a person or, failing that, its seed failed: the statements of the scheduler's next writer turn over the group and the rows they returned, and whether the pass after it ended every member, as cancelled with the seed or as skipped.
pub(crate) async fn member_turn_cost(
    store: &ControlStore,
    (members, cancelled): (usize, bool),
) -> (usize, usize, bool) {
    use crate::runs::claims_helpers::apply;
    use crate::runs::groups_helpers::{advance, finish, next_member, queue_group};
    use crate::runs::test_types::GroupMember;
    use dagnet_auth::credentials::models::AuditContext;
    use dagnet_server::runs::main::groups::advance_group::advance_group;
    use dagnet_server::runs::models::RunOutcome;
    use dagnet_store::store::main::begin::begin;
    use dagnet_store::store::main::commit::commit;
    use dagnet_store::store::models::TransactionMode;
    use dagnet_store::store::testing::{ROWS, STATEMENTS};
    use serde_json::json;

    let (lease, scope, _) = setup(store).await;
    let names: Vec<(String, [String; 1])> = (0..members)
        .map(|index| {
            (
                format!("member_job_{index:03}"),
                [format!("member_{index:03}")],
            )
        })
        .collect();
    let nodes: Vec<[&str; 1]> = names.iter().map(|(_, [node])| [node.as_str()]).collect();
    let mut group_members: Vec<GroupMember<'_>> = vec![("seed_job", &["seed"])];
    group_members.extend(
        names
            .iter()
            .zip(&nodes)
            .map(|((job, _), node)| (job.as_str(), node.as_slice())),
    );
    let mut order = serde_json::Map::from_iter([("seed_job".to_owned(), json!([]))]);
    order.extend(
        names
            .iter()
            .map(|(job, _)| (job.clone(), json!(["seed_job"]))),
    );
    let failure: serde_json::Map<String, serde_json::Value> = names
        .iter()
        .map(|(job, _)| (job.clone(), json!("skip")))
        .collect();
    let declaration = json!({"jobs": order, "dependency_failure": failure});
    let group = queue_group(store, scope, (declaration, &group_members)).await;
    let seed = next_member(store, &lease, scope.0).await;
    let operator = AuditContext {
        actor: "orders-operator".into(),
        granting_role: "admin".into(),
        request_id: Uuid::now_v7(),
        ip_address: None,
    };
    let cancel = FakeChangeRequest {
        event_id: Uuid::now_v7(),
        run_id: group.run_id,
        claim_id: None,
        change: FakeChange::CancelRequested {
            actor: operator.actor.clone(),
            reason: "Cancel the products".into(),
        },
    };
    let ending = [
        (NodeOutcome::Failed, RunOutcome::Failed),
        (NodeOutcome::Cancelled, RunOutcome::Cancelled),
    ][usize::from(cancelled)];
    for _ in 0..usize::from(cancelled) {
        apply(store, RunAuthority::Operator(&operator), &cancel)
            .await
            .expect("cancel the group");
    }
    finish(store, &seed, ending).await;
    let turn = async {
        let transaction = begin(store, TransactionMode::Write).await.expect("begin");
        let (transaction, _) = advance_group::<FakeHost>(
            transaction,
            (group.run_id, None, None),
            &BTreeMap::new(),
            None,
        )
        .await
        .expect("advance the group");
        commit(transaction).await.expect("commit");
        (STATEMENTS.with(Cell::get), ROWS.with(Cell::get))
    };
    let (statements, rows) = STATEMENTS
        .scope(Cell::new(0), ROWS.scope(Cell::new(0), turn))
        .await;
    advance(store, &lease, scope.0).await;
    let ended = [
        (members_in(store, group.run_id, "skipped").await, members),
        (
            members_in(store, group.run_id, "cancelled").await,
            members + 1,
        ),
    ][usize::from(cancelled)];
    (statements, rows, ended.0 == ended.1)
}
