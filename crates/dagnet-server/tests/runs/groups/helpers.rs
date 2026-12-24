//! A group run of a staging member and a marts member that runs after it, started with staging claimed, and the reads a run page makes of its family.

use crate::runs::claims_helpers::{fake_request, queue_fake, report};
use crate::runs::helpers::TARGET;
use crate::runs::takeover_helpers::setup;
use crate::runs::test_types::{
    FakeChange, FakeClaim, FakeHost, FakeRecord, FakeRequest, StartedGroup,
};
use dagnet_server::groups::models::{JobGroupDefinition, RunStatus};
use dagnet_server::runs::main::execution::advance_groups::advance_groups;
use dagnet_server::runs::main::execution::claim_next_run::claim_next_run;
use dagnet_server::runs::main::lifecycle::run_family_in::run_family_in;
use dagnet_server::runs::models::{FamilyPage, NodeOutcome, RunOutcome};
use dagnet_store::store::main::begin::begin;
use dagnet_store::store::main::commit::commit;
use dagnet_store::store::models::{ControlStore, TransactionMode};
use std::collections::BTreeMap;
use uuid::Uuid;

/// A group run whose `marts_job` member runs after its `staging_job` member, queued with both members, the group started and staging claimed.
pub(crate) async fn start_group(store: &ControlStore) -> StartedGroup {
    let (lease, (location_id, snapshot_id), _) = setup(store).await;
    let declaration: JobGroupDefinition<()> = serde_json::from_value(serde_json::json!({
        "jobs": {"staging_job": [], "marts_job": ["staging_job"]},
    }))
    .expect("group declaration");
    let scope = (location_id, snapshot_id);
    let group = FakeRequest {
        job_key: Some("nightly_group".into()),
        group: Some(declaration),
        ..fake_request(scope, 1, 0, &[])
    };
    let member = |id, job: &str, nodes: &[&str]| FakeRequest {
        job_key: Some(job.into()),
        parent_run_id: Some(group.run_id),
        ..fake_request(scope, id, 0, nodes)
    };
    let members = [
        member(2, "staging_job", &["customers"]),
        member(3, "marts_job", &["orders"]),
    ];
    queue_fake(store, std::slice::from_ref(&group)).await;
    queue_fake(store, &members).await;
    let dispatch = (location_id, TARGET);
    advance_groups::<FakeHost>(store, &lease, (&BTreeMap::new(), dispatch))
        .await
        .expect("start group");
    let staging = claim_next_run::<FakeHost>(store, &lease, &BTreeMap::new(), Some(dispatch))
        .await
        .expect("claim staging")
        .expect("staging ready");
    StartedGroup {
        location_id,
        group: group.run_id,
        staging,
    }
}

/// The family of `run_id` changed since `since`, as a run page reads it.
pub(crate) async fn run_family(
    store: &ControlStore,
    scope: (Uuid, &str),
    (run_id, since): (Uuid, Option<i64>),
) -> FamilyPage<FakeRecord> {
    let transaction = begin(store, TransactionMode::Read).await.expect("begin");
    let (transaction, family) = run_family_in::<FakeHost>(transaction, scope, (run_id, since))
        .await
        .expect("family");
    commit(transaction).await.expect("commit");
    family.expect("run in its family")
}

/// `held` with `answer` applied as a run page applies it: the runs it carries replace those held, and runs no longer in the family go.
pub(crate) fn apply_run_family(
    held: &mut BTreeMap<Uuid, RunStatus>,
    answer: &FamilyPage<FakeRecord>,
) {
    held.retain(|run_id, _| !answer.full && answer.run_ids.contains(run_id));
    held.extend(answer.runs.iter().map(|run| (run.run_id, run.status)));
}

/// `claim`'s worker reports its run started, each of its nodes ended with `node`, then the run ended with `outcome`.
pub(crate) async fn finish(
    store: &ControlStore,
    claim: &FakeClaim,
    (node, outcome): (NodeOutcome, RunOutcome),
) {
    report(store, claim, FakeChange::Started).await;
    for node_key in &claim.request.selection {
        let change = FakeChange::NodeFinished {
            node_key: node_key.clone(),
            outcome: node,
            error_message: None,
            phase: None,
            skipped_because_of: None,
            error_code: None,
        };
        report(store, claim, change).await;
    }
    let ended = FakeChange::Finished {
        outcome,
        reason: "completed".into(),
        reason_code: None,
        exit_code: None,
    };
    report(store, claim, ended).await;
}
