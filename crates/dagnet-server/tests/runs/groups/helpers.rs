//! Group runs queued with their members, members claimed and reported as a run process would, and what a group stores and a run page reads of it.

use crate::runs::claims_helpers::{apply, fake_request, queue_fake, report};
use crate::runs::helpers::TARGET;
use crate::runs::takeover_helpers::setup;
use crate::runs::test_types::{
    FakeChange, FakeClaim, FakeHost, FakeRecord, FakeRequest, GroupFinishSummary, GroupMember,
    JobRetryOutcome, MemberCancelOutcome, ReplacedRetryOutcome, RunningRetryOutcome, StartedGroup,
};
use dagnet_auth::credentials::models::AuditContext;
use dagnet_control::scheduler::models::SchedulerLease;
use dagnet_server::group_outcomes::models::JobGroupRootFailure;
use dagnet_server::groups::models::{JobGroupDefinition, RunStatus};
use dagnet_server::runs::main::execution::advance_groups::advance_groups;
use dagnet_server::runs::main::execution::claim_next_run::claim_next_run;
use dagnet_server::runs::main::groups::root_failures::root_failures;
use dagnet_server::runs::main::lifecycle::finished_failure::finished_failure;
use dagnet_server::runs::main::lifecycle::run_family_in::run_family_in;
use dagnet_server::runs::models::{FamilyPage, NodeOutcome, RunAuthority, RunOutcome};
use dagnet_server::runs::types::RunChangeKind;
use dagnet_store::store::errors::ControlError;
use dagnet_store::store::main::begin::begin;
use dagnet_store::store::main::commit::commit;
use dagnet_store::store::main::query::query;
use dagnet_store::store::main::write::write;
use dagnet_store::store::models::{ControlStore, Parameter, TransactionMode};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use uuid::Uuid;

/// The node columns a group run copies from its members.
const NODE_COLUMNS: &str = "n.node_key, n.status, n.error_code, n.skipped_because_of";

/// Queue group run number 1 declared by `declaration`, whose selection is every member's, and its `members`, each a job and its nodes, whose first tries take the run IDs the run core derives from the group run and the job: the group's request.
pub(crate) async fn queue_group(
    store: &ControlStore,
    scope: (Uuid, Uuid),
    (declaration, members): (Value, &[GroupMember<'_>]),
) -> FakeRequest {
    queue_group_numbered(store, scope, (1, declaration, members)).await
}

/// Queue group run number `number` declared by `declaration`, waiting while another run of its job runs, whose selection is every member's, and its `members`, each a job and its nodes, whose first tries take the run IDs the run core derives from the group run and the job: the group's request.
async fn queue_group_numbered(
    store: &ControlStore,
    scope: (Uuid, Uuid),
    group: (u128, Value, &[GroupMember<'_>]),
) -> FakeRequest {
    queue_group_with(store, scope, group, &BTreeMap::new()).await
}

/// Queue group run number `number` as `queue_group_numbered` does, each member needing `job_concurrency_limits`.
async fn queue_group_with(
    store: &ControlStore,
    scope: (Uuid, Uuid),
    (number, declaration, members): (u128, Value, &[GroupMember<'_>]),
    job_concurrency_limits: &BTreeMap<
        String,
        dagnet_server::declarations::models::JobConcurrencySlots,
    >,
) -> FakeRequest {
    let declaration: JobGroupDefinition<()> =
        serde_json::from_value(declaration).expect("group declaration");
    let nodes: Vec<&str> = members
        .iter()
        .flat_map(|(_, nodes)| nodes.iter().copied())
        .collect();
    let group = FakeRequest {
        job_key: Some("nightly_group".into()),
        group: Some(declaration),
        exclusive: true,
        ..fake_request(scope, number, 0, &nodes)
    };
    let members: Vec<FakeRequest> = members
        .iter()
        .map(|(job, nodes)| FakeRequest {
            run_id: Uuid::new_v5(&group.run_id, job.as_bytes()),
            job_key: Some((*job).into()),
            parent_run_id: Some(group.run_id),
            job_concurrency_limits: job_concurrency_limits.clone(),
            ..fake_request(scope, 0, 0, nodes)
        })
        .collect();
    queue_fake(store, std::slice::from_ref(&group)).await;
    queue_fake(store, &members).await;
    group
}

/// One scheduler pass over the location's groups.
pub(crate) async fn advance(store: &ControlStore, lease: &SchedulerLease, location_id: Uuid) {
    advance_groups::<FakeHost>(store, lease, (&BTreeMap::new(), (location_id, TARGET)))
        .await
        .expect("advance groups");
}

/// The next member a run process claims, after a scheduler pass.
pub(crate) async fn next_member(
    store: &ControlStore,
    lease: &SchedulerLease,
    location_id: Uuid,
) -> FakeClaim {
    advance(store, lease, location_id).await;
    claim_next_run::<FakeHost>(store, lease, &BTreeMap::new(), Some((location_id, TARGET)))
        .await
        .expect("claim")
        .expect("a member is claimable")
}

/// A group run whose `marts_job` member runs after its `staging_job` member, queued with both members, the group started and staging claimed.
pub(crate) async fn start_group(store: &ControlStore) -> StartedGroup {
    let (lease, (location_id, snapshot_id), _) = setup(store).await;
    let members: [GroupMember<'_>; 2] =
        [("staging_job", &["customers"]), ("marts_job", &["orders"])];
    let declaration = json!({"jobs": {"staging_job": [], "marts_job": ["staging_job"]}});
    let group = queue_group(store, (location_id, snapshot_id), (declaration, &members)).await;
    let staging = next_member(store, &lease, location_id).await;
    StartedGroup {
        location_id,
        group: group.run_id,
        staging,
    }
}

/// The key of the wide member's node at `index`.
pub(crate) fn wide_node(index: usize) -> String {
    format!("wide_{index:04}")
}

/// A group whose `seed_job` builds `seed`, then whose `wide_job`, skipped when the seed fails, builds four wide nodes; its seed succeeded and its wide member has reported `reports`: its location, its run ID, the scheduler's lease and the wide member's claim.
async fn running_wide_member(
    store: &ControlStore,
    reports: Vec<FakeChange>,
) -> (Uuid, Uuid, SchedulerLease, FakeClaim) {
    let (lease, (location_id, snapshot_id), _) = setup(store).await;
    let wide: Vec<String> = (0..4).map(wide_node).collect();
    let wide: Vec<&str> = wide.iter().map(String::as_str).collect();
    let members: [GroupMember<'_>; 2] = [("seed_job", &["seed"]), ("wide_job", &wide)];
    let declaration = json!({
        "jobs": {"seed_job": [], "wide_job": ["seed_job"]},
        "dependency_failure": {"wide_job": "skip"},
    });
    let group = queue_group(store, (location_id, snapshot_id), (declaration, &members)).await;
    let seed = next_member(store, &lease, location_id).await;
    finish(store, &seed, (NodeOutcome::Success, RunOutcome::Success)).await;
    let claim = next_member(store, &lease, location_id).await;
    for change in reports {
        report(store, &claim, change).await;
    }
    (location_id, group.run_id, lease, claim)
}

/// What the group stores once its wide member, having reported `reports`, ends and the scheduler ends the group.
pub(crate) async fn end_reporting(
    store: &ControlStore,
    reports: Vec<FakeChange>,
) -> GroupFinishSummary {
    let (location_id, group, lease, _) = running_wide_member(store, reports).await;
    for _ in 0..2 {
        advance(store, &lease, location_id).await;
    }
    group_summary(store, group).await
}

/// What the group stores once an operator cancels it while its wide member runs, having reported `reports`, the member ends cancelled and the scheduler ends the group; and whether the scheduler's pass after the cancel asked the running member to cancel, before it ended.
pub(crate) async fn end_cancelling(
    store: &ControlStore,
    reports: Vec<FakeChange>,
) -> (GroupFinishSummary, bool) {
    let (location_id, group, lease, wide) = running_wide_member(store, reports).await;
    let operator = AuditContext {
        actor: "orders-operator".into(),
        granting_role: "admin".into(),
        request_id: Uuid::now_v7(),
        ip_address: None,
    };
    let cancel = crate::runs::test_types::FakeChangeRequest {
        event_id: Uuid::now_v7(),
        run_id: group,
        claim_id: None,
        change: FakeChange::CancelRequested {
            actor: operator.actor.clone(),
            reason: "Cancel the products".into(),
        },
    };
    apply(store, RunAuthority::Operator(&operator), &cancel)
        .await
        .expect("cancel group");
    advance(store, &lease, location_id).await;
    let asked = rows(
        store,
        "SELECT run_id FROM {prefix}runs WHERE run_id=$1 AND cancel_requested_at IS NOT NULL",
        vec![Parameter::Id(wide.request.run_id)],
    )
    .await;
    report(store, &wide, member_finished(RunOutcome::Cancelled)).await;
    for _ in 0..2 {
        advance(store, &lease, location_id).await;
    }
    (group_summary(store, group).await, !asked.is_empty())
}

/// Once the seed and the wide member succeeded, mark the group's `wide_0002` node finished as a stray writer might, then let the scheduler try to end the group: its refusal, and the group's status and node statuses after it.
pub(crate) async fn end_with_a_finished_group_node(
    store: &ControlStore,
) -> (String, String, Vec<(String, String)>) {
    let mut reports = vec![FakeChange::Started];
    reports.extend((0..4).map(|index| node_finished(&wide_node(index), NodeOutcome::Success)));
    reports.push(member_finished(RunOutcome::Success));
    let (location_id, group, lease, _) = running_wide_member(store, reports).await;
    rows(
        store,
        "UPDATE {prefix}run_nodes SET status='success' WHERE run_id=$1 AND node_key=$2",
        vec![Parameter::Id(group), Parameter::Text(wide_node(2))],
    )
    .await;
    let refusal: ControlError =
        advance_groups::<FakeHost>(store, &lease, (&BTreeMap::new(), (location_id, TARGET)))
            .await
            .expect_err("the scheduler refuses to finish a finished node");
    let status = rows(
        store,
        "SELECT status FROM {prefix}runs WHERE run_id=$1",
        vec![Parameter::Id(group)],
    )
    .await;
    let own = rows(
        store,
        "SELECT n.node_key, n.status FROM {prefix}run_nodes n WHERE n.run_id=$1 AND n.kind='node' ORDER BY n.node_key",
        vec![Parameter::Id(group)],
    )
    .await;
    (
        refusal.to_string(),
        status[0]["status"].as_str().expect("status").to_owned(),
        own.iter().map(node_status).collect(),
    )
}

/// What ended group run `group` stores of its nodes.
async fn group_summary(store: &ControlStore, group: Uuid) -> GroupFinishSummary {
    let ended = rows(
        store,
        "SELECT status, node_counts_json FROM {prefix}runs WHERE run_id=$1",
        vec![Parameter::Id(group)],
    )
    .await;
    let members = rows(
        store,
        &format!(
            "SELECT {NODE_COLUMNS} FROM {{prefix}}run_nodes n JOIN {{prefix}}runs r ON r.run_id=n.run_id \
             WHERE r.parent_run_id=$1 AND n.kind='node' ORDER BY n.node_key"
        ),
        vec![Parameter::Id(group)],
    )
    .await;
    let own = rows(
        store,
        &format!(
            "SELECT {NODE_COLUMNS} FROM {{prefix}}run_nodes n WHERE n.run_id=$1 AND n.kind='node' ORDER BY n.node_key"
        ),
        vec![Parameter::Id(group)],
    )
    .await;
    let unfinished = rows(
        store,
        "SELECT n.node_key FROM {prefix}run_nodes n WHERE n.run_id=$1 AND n.kind='node' \
         AND (n.finished_storage_id IS NULL OR n.ended_at IS NULL)",
        vec![Parameter::Id(group)],
    )
    .await;
    let finished = rows(
        store,
        "SELECT e.payload FROM {prefix}run_nodes n JOIN {events} e ON e.storage_id=n.finished_storage_id \
         WHERE n.run_id=$1 AND n.node_key=$2 AND n.kind='node'",
        vec![Parameter::Id(group), Parameter::Text(wide_node(1))],
    )
    .await;
    let links = rows(
        store,
        "SELECT n.node_key, n.changed_storage_id, n.finished_storage_id, e.payload FROM {prefix}run_nodes n \
         JOIN {events} e ON e.storage_id=n.finished_storage_id WHERE n.run_id=$1 AND n.kind='node'",
        vec![Parameter::Id(group)],
    )
    .await;
    GroupFinishSummary {
        status: ended[0]["status"].as_str().expect("status").to_owned(),
        statuses: own.iter().map(node_status).collect(),
        counts: serde_json::from_value(json_column(&ended[0]["node_counts_json"]))
            .expect("node counts"),
        copies_members: own == members,
        unfinished: unfinished.len(),
        failure: finished.first().map_or((None, None), |row| {
            finished_failure::<FakeChange>(&json_column(&row["payload"])).expect("stored finish")
        }),
        own_events: links.len() == own.len() && links.iter().all(finishes_own_event),
    }
}

/// What a group of four wide nodes stores once its seed succeeded and its wide member ended with `statuses` on them.
pub(crate) fn summary(
    status: RunStatus,
    statuses: [&str; 4],
    failure: (Option<&str>, Option<&str>),
) -> GroupFinishSummary {
    let mut nodes: Vec<(String, String)> = vec![("seed".into(), "success".into())];
    nodes.extend((0..4).map(wide_node).zip(statuses.map(str::to_owned)));
    let mut counts: BTreeMap<String, i64> = BTreeMap::new();
    for (_, node_status) in &nodes {
        *counts.entry(node_status.clone()).or_default() += 1;
    }
    GroupFinishSummary {
        status: serde_json::to_value(status)
            .expect("status")
            .as_str()
            .expect("status text")
            .to_owned(),
        statuses: nodes,
        counts,
        copies_members: true,
        unfinished: 0,
        failure: (failure.0.map(str::to_owned), failure.1.map(str::to_owned)),
        own_events: true,
    }
}

/// A node finish as a run process reports it.
pub(crate) fn node_finished(node_key: &str, outcome: NodeOutcome) -> FakeChange {
    FakeChange::NodeFinished {
        node_key: node_key.into(),
        outcome,
        error_message: None,
        phase: None,
        skipped_because_of: None,
        error_code: None,
    }
}

/// The member ends as `outcome`.
pub(crate) fn member_finished(outcome: RunOutcome) -> FakeChange {
    FakeChange::Finished {
        outcome,
        reason: "synthetic member ended".into(),
        reason_code: None,
        exit_code: Some(1),
    }
}

/// `claim`'s run process reports its run started, each of its nodes ended with `node`, then the run ended with `outcome`.
pub(crate) async fn finish(
    store: &ControlStore,
    claim: &FakeClaim,
    (node, outcome): (NodeOutcome, RunOutcome),
) {
    report(store, claim, FakeChange::Started).await;
    for node_key in &claim.request.selection {
        report(store, claim, node_finished(node_key, node)).await;
    }
    report(store, claim, member_finished(outcome)).await;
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

/// The rows `sql` returns, in one writer turn.
async fn rows(store: &ControlStore, sql: &str, parameters: Vec<Parameter>) -> Vec<Value> {
    let sql = sql.to_owned();
    write(store, move |transaction| async move {
        query(transaction, &sql, parameters).await
    })
    .await
    .expect("rows")
    .into_iter()
    .map(|row| serde_json::to_value(row).expect("row"))
    .collect()
}

/// A JSON column as a value, whether the backend stored it as text or as JSON.
fn json_column(column: &Value) -> Value {
    column.as_str().map_or_else(
        || column.clone(),
        |text| serde_json::from_str(text).expect("JSON column"),
    )
}

/// Whether a node row's stored finish is its own node's finish, and its last change that finish.
fn finishes_own_event(row: &Value) -> bool {
    let change = FakeChange::stored(&json_column(&row["payload"])).expect("stored change");
    change.as_ref().and_then(FakeChange::node_key) == row["node_key"].as_str()
        && row["changed_storage_id"] == row["finished_storage_id"]
}

/// A node row's key and status.
fn node_status(row: &Value) -> (String, String) {
    (
        row["node_key"].as_str().expect("key").into(),
        row["status"].as_str().expect("status").into(),
    )
}

/// A group whose `marts_job` and `inventory_job` members run after its `staging_job` member under the group's `dependency_failure` policies; staging fails, and the scheduler reacts. Each dependent member's job and whether a run process claimed it, then the group's status once the scheduler ended it.
pub(crate) async fn dependents_after_a_failure(
    store: &ControlStore,
    dependency_failure: Value,
) -> (BTreeMap<String, String>, String) {
    let (lease, location_id, group) = dependency_group(store, dependency_failure).await;
    let staging = next_member(store, &lease, location_id).await;
    let scope = Some((location_id, TARGET));
    let waiting = claim_next_run::<FakeHost>(store, &lease, &BTreeMap::new(), scope)
        .await
        .expect("dependents wait");
    assert!(
        waiting.is_none(),
        "dependents wait for the job they read from"
    );
    finish(store, &staging, (NodeOutcome::Failed, RunOutcome::Failed)).await;
    advance(store, &lease, location_id).await;
    let mut reactions = BTreeMap::new();
    for _ in 0..2 {
        let Some(claim) = claim_next_run::<FakeHost>(store, &lease, &BTreeMap::new(), scope)
            .await
            .expect("claim dependent")
        else {
            break;
        };
        let job = claim.request.job_key.clone().expect("member job");
        reactions.insert(job, "claimed".to_owned());
        finish(store, &claim, (NodeOutcome::Success, RunOutcome::Success)).await;
    }
    let ended = rows(
        store,
        "SELECT job_key, status FROM {prefix}runs WHERE parent_run_id=$1 AND job_key<>'staging_job'",
        vec![Parameter::Id(group.run_id)],
    )
    .await;
    for row in ended {
        let job = row["job_key"].as_str().expect("job").to_owned();
        let status = row["status"].as_str().expect("status").to_owned();
        reactions.entry(job).or_insert(status);
    }
    for _ in 0..2 {
        advance(store, &lease, location_id).await;
    }
    let status = rows(
        store,
        "SELECT status FROM {prefix}runs WHERE run_id=$1",
        vec![Parameter::Id(group.run_id)],
    )
    .await;
    (
        reactions,
        status[0]["status"].as_str().expect("status").to_owned(),
    )
}

/// A group whose `marts_job` and `inventory_job` members run after its `staging_job` member under the group's `dependency_failure` policies, queued at a new location: the scheduler's lease, the location and the group's request.
async fn dependency_group(
    store: &ControlStore,
    dependency_failure: Value,
) -> (SchedulerLease, Uuid, FakeRequest) {
    let (lease, (location_id, snapshot_id), _) = setup(store).await;
    let members: [GroupMember<'_>; 3] = [
        ("staging_job", &["customers"]),
        ("marts_job", &["orders"]),
        ("inventory_job", &["inventory"]),
    ];
    let declaration = json!({
        "jobs": {"staging_job": [], "marts_job": ["staging_job"], "inventory_job": ["staging_job"]},
        "dependency_failure": dependency_failure,
    });
    let group = queue_group(store, (location_id, snapshot_id), (declaration, &members)).await;
    (lease, location_id, group)
}

/// The dependency group run with each member ending as `outcomes` says for its job: the jobs that ran, sorted, and the group's status once the scheduler ended it.
pub(crate) async fn group_ending_as(
    store: &ControlStore,
    outcomes: &BTreeMap<&str, (NodeOutcome, RunOutcome)>,
) -> (Vec<String>, String) {
    let (lease, location_id, group) = dependency_group(store, json!({})).await;
    let scope = Some((location_id, TARGET));
    let mut ended = Vec::new();
    for _ in 0..3 {
        advance(store, &lease, location_id).await;
        for _ in 0..2 {
            let Some(claim) = claim_next_run::<FakeHost>(store, &lease, &BTreeMap::new(), scope)
                .await
                .expect("claim member")
            else {
                break;
            };
            let job = claim.request.job_key.clone().expect("member job");
            finish(store, &claim, outcomes[job.as_str()]).await;
            ended.push(job);
        }
    }
    for _ in 0..2 {
        advance(store, &lease, location_id).await;
    }
    ended.sort_unstable();
    let status = rows(
        store,
        "SELECT status FROM {prefix}runs WHERE run_id=$1",
        vec![Parameter::Id(group.run_id)],
    )
    .await;
    (
        ended,
        status[0]["status"].as_str().expect("status").to_owned(),
    )
}

/// Two runs of the dependency group, each waiting while the other runs, queued one after the other: whether the second waits on the first in the queue listing, the group each claimed member belongs to (0 or 1) in claim order, and the two groups' statuses once the scheduler ended them.
pub(crate) async fn overlapping_groups(
    store: &ControlStore,
) -> (bool, Vec<u128>, (String, String)) {
    use crate::runs::claims_helpers::listed_runs;
    use dagnet_server::groups::models::QueueWait;
    use dagnet_server::runs::types::RunsListing;

    let (lease, (location_id, snapshot_id), _) = setup(store).await;
    let declaration = json!({
        "jobs": {"staging_job": [], "marts_job": ["staging_job"], "inventory_job": ["staging_job"]},
    });
    let mut groups = Vec::new();
    for number in [1, 11] {
        let members: [GroupMember<'_>; 3] = [
            ("staging_job", &["customers"]),
            ("marts_job", &["orders"]),
            ("inventory_job", &["inventory"]),
        ];
        let group = queue_group_numbered(
            store,
            (location_id, snapshot_id),
            (number, declaration.clone(), &members),
        )
        .await;
        groups.push(group.run_id);
        advance(store, &lease, location_id).await;
    }
    let (queued, _) = listed_runs(store, location_id, RunsListing::Queue(20)).await;
    let waits = queued
        .iter()
        .find(|record| record.run_id == groups[1])
        .and_then(|record| record.queue.as_ref())
        .is_some_and(|queue| {
            queue
                .waits
                .contains(&QueueWait::JobRunning { run_id: groups[0] })
        });
    let scope = Some((location_id, TARGET));
    let mut order = Vec::new();
    for _ in 0..4 {
        for _ in 0..2 {
            advance(store, &lease, location_id).await;
        }
        for _ in 0..2 {
            let Some(claim) = claim_next_run::<FakeHost>(store, &lease, &BTreeMap::new(), scope)
                .await
                .expect("claim member")
            else {
                break;
            };
            let parent = claim.request.parent_run_id.expect("group member");
            order.push(u128::from(parent != groups[0]));
            finish(store, &claim, (NodeOutcome::Success, RunOutcome::Success)).await;
        }
    }
    for _ in 0..2 {
        advance(store, &lease, location_id).await;
    }
    let status = |rows: Vec<Value>| rows[0]["status"].as_str().expect("status").to_owned();
    let sql = "SELECT status FROM {prefix}runs WHERE run_id=$1";
    let first = status(rows(store, sql, vec![Parameter::Id(groups[0])]).await);
    let second = status(rows(store, sql, vec![Parameter::Id(groups[1])]).await);
    (waits, order, (first, second))
}

/// A person's group run whose `staging_job_retried` member retries once after it fails, with `marts_job` after it: staging fails, its retry ends as `retry_outcome` and marts, when it runs, as the retry did. Each claimed member's job and try in claim order, and the group's status once the scheduler ended it.
pub(crate) async fn member_retrying_once(
    store: &ControlStore,
    staging_nodes: &[&str],
    retry_outcome: (NodeOutcome, RunOutcome),
) -> (Vec<(String, Option<u8>)>, String) {
    let (lease, (location_id, snapshot_id), _) = setup(store).await;
    let members: [GroupMember<'_>; 2] = [
        ("staging_job_retried", staging_nodes),
        ("marts_job", &["orders"]),
    ];
    let declaration =
        json!({"jobs": {"staging_job_retried": [], "marts_job": ["staging_job_retried"]}});
    let group = queue_group(store, (location_id, snapshot_id), (declaration, &members)).await;
    let scope = Some((location_id, TARGET));
    let staging = next_member(store, &lease, location_id).await;
    let mut claimed = vec![(
        staging.request.job_key.clone().expect("member job"),
        staging.request.member_attempt,
    )];
    finish(store, &staging, (NodeOutcome::Failed, RunOutcome::Failed)).await;
    for _ in 0..3 {
        for _ in 0..3 {
            advance(store, &lease, location_id).await;
        }
        let Some(claim) = claim_next_run::<FakeHost>(store, &lease, &BTreeMap::new(), scope)
            .await
            .expect("claim member")
        else {
            break;
        };
        claimed.push((
            claim.request.job_key.clone().expect("member job"),
            claim.request.member_attempt,
        ));
        finish(store, &claim, retry_outcome).await;
    }
    for _ in 0..3 {
        advance(store, &lease, location_id).await;
    }
    let status = rows(
        store,
        "SELECT status FROM {prefix}runs WHERE run_id=$1",
        vec![Parameter::Id(group.run_id)],
    )
    .await;
    (
        claimed,
        status[0]["status"].as_str().expect("status").to_owned(),
    )
}

/// A person's cancel of member `job` of `group`'s run, with `reason`, by the administrator: whether it was new, or the refusal's text.
async fn cancel_member(
    store: &ControlStore,
    (context, administrator): (&AuditContext, Uuid),
    request: &dagnet_server::runs::models::CancelMemberRequest,
) -> Result<bool, String> {
    use dagnet_server::runs::main::requests::cancel_member_in::cancel_member_in;

    let (context, request) = (context.clone(), request.clone());
    write(store, move |transaction| async move {
        cancel_member_in::<FakeHost>(transaction, (&context, administrator), &request).await
    })
    .await
    .map_err(|error| error.to_string())
}

/// A group run whose `marts_job` member waits in the queue behind its running `staging_job` member, which a person cancels: the refusals of a cancel without a reason and of one for a job outside the group, whether the cancel and its replay were new, marts's status and reason, the refusal of a fresh cancel of ended marts, whether staging carried on, and the group's status and reason once staging succeeded and the scheduler ended the group.
pub(crate) async fn cancel_a_queued_member(store: &ControlStore) -> MemberCancelOutcome {
    use dagnet_server::runs::models::CancelMemberRequest;

    let (lease, (location_id, snapshot_id), (context, administrator)) = setup(store).await;
    let members: [GroupMember<'_>; 2] =
        [("staging_job", &["customers"]), ("marts_job", &["orders"])];
    let declaration = json!({"jobs": {"staging_job": [], "marts_job": ["staging_job"]}});
    let group = queue_group(store, (location_id, snapshot_id), (declaration, &members)).await;
    let staging = next_member(store, &lease, location_id).await;
    let credentials = (&context, administrator);
    let request = |job: &str, reason: &str| CancelMemberRequest {
        event_id: Uuid::now_v7(),
        job_group_run_id: group.run_id,
        job_key: job.into(),
        reason: reason.into(),
        force: false,
    };
    let mut refusals = Vec::new();
    for (job, reason) in [
        ("marts_job", " "),
        ("inventory_job", "The orders feed is wrong"),
    ] {
        let refused = cancel_member(store, credentials, &request(job, reason)).await;
        refusals.push(refused.expect_err("refused"));
    }
    let cancel = request("marts_job", "The orders feed is wrong");
    let applied = cancel_member(store, credentials, &cancel).await;
    let replayed = cancel_member(store, credentials, &cancel).await;
    let marts = rows(
        store,
        "SELECT status, status_reason FROM {prefix}runs WHERE run_id=$1",
        vec![Parameter::Id(Uuid::new_v5(&group.run_id, b"marts_job"))],
    )
    .await;
    let again = cancel_member(store, credentials, &request("marts_job", "Once more")).await;
    let staging_row = rows(
        store,
        "SELECT status, cancel_requested_at FROM {prefix}runs WHERE run_id=$1",
        vec![Parameter::Id(staging.request.run_id)],
    )
    .await;
    finish(store, &staging, (NodeOutcome::Success, RunOutcome::Success)).await;
    for _ in 0..2 {
        advance(store, &lease, location_id).await;
    }
    let ended = rows(
        store,
        "SELECT status, status_reason FROM {prefix}runs WHERE run_id=$1",
        vec![Parameter::Id(group.run_id)],
    )
    .await;
    let text = |row: &Value, column: &str| row[column].as_str().unwrap_or_default().to_owned();
    MemberCancelOutcome {
        refusals,
        applied: (applied.expect("cancel"), replayed.expect("replay")),
        cancelled: (text(&marts[0], "status"), text(&marts[0], "status_reason")),
        ended_refusal: again.expect_err("an ended member is refused"),
        staging_carried_on: serde_json::from_value::<RunStatus>(staging_row[0]["status"].clone())
            .is_ok_and(|status| !status.is_terminal())
            && staging_row[0]["cancel_requested_at"].is_null(),
        group: (text(&ended[0], "status"), text(&ended[0], "status_reason")),
    }
}

/// A person's retry of member `job` of `group`'s run with `scope`, by the administrator: whether it was new, or the refusal's text.
async fn retry_member(
    store: &ControlStore,
    (context, administrator): (&AuditContext, Uuid),
    (group, job, scope): (Uuid, &str, dagnet_server::runs::models::RetryMemberScope),
) -> Result<(Uuid, bool), String> {
    use dagnet_server::runs::main::requests::member_retry_in::member_retry_in;
    use dagnet_server::runs::models::RetryMemberRequest;

    let request = RetryMemberRequest {
        run_id: Uuid::now_v7(),
        job_group_run_id: group,
        job_key: job.into(),
        scope,
        reason: "Retried from the web UI".into(),
    };
    let (transaction, applied) =
        member_retry_in::<FakeHost>(store, (context, administrator), &request)
            .await
            .map_err(|error| error.to_string())?;
    commit(transaction).await.expect("commit");
    Ok((request.run_id, applied))
}

/// A group run whose `staging_job` member builds customers, inventory and products, with `marts_job` after it, queued with staging claimed: the scheduler's lease, the location, the group's run ID, staging's claim and the administrator's credentials.
async fn staging_three_nodes(
    store: &ControlStore,
) -> (SchedulerLease, Uuid, Uuid, FakeClaim, (AuditContext, Uuid)) {
    let (lease, (location_id, snapshot_id), credentials) = setup(store).await;
    let members: [GroupMember<'_>; 2] = [
        ("staging_job", &["customers", "inventory", "products"]),
        ("marts_job", &["orders"]),
    ];
    let declaration = json!({"jobs": {"staging_job": [], "marts_job": ["staging_job"]}});
    let group = queue_group(store, (location_id, snapshot_id), (declaration, &members)).await;
    let staging = next_member(store, &lease, location_id).await;
    (lease, location_id, group.run_id, staging, credentials)
}

/// Staging ends customers and products as `outcomes` say, inventory skipped because of customers, and fails; then a person retries it with `scope`: the retry's run ID, and the attempt a run process claims next, with its try and nodes.
pub(crate) async fn retry_with_scope(
    store: &ControlStore,
    (outcomes, scope): (
        (NodeOutcome, NodeOutcome),
        dagnet_server::runs::models::RetryMemberScope,
    ),
) -> (Uuid, (Uuid, Option<u8>, Vec<String>)) {
    let (lease, location_id, group, staging, (context, administrator)) =
        staging_three_nodes(store).await;
    let (customers, products) = outcomes;
    let mut changes = vec![
        FakeChange::Started,
        node_finished("customers", customers),
        FakeChange::NodeFinished {
            node_key: "inventory".into(),
            outcome: NodeOutcome::Skipped,
            error_message: None,
            phase: None,
            skipped_because_of: Some("customers".into()),
            error_code: None,
        },
    ];
    changes.push(node_finished("products", products));
    changes.push(member_finished(RunOutcome::Failed));
    for change in changes {
        report(store, &staging, change).await;
    }
    advance(store, &lease, location_id).await;
    let (retry, applied) = retry_member(
        store,
        (&context, administrator),
        (group, "staging_job", scope),
    )
    .await
    .expect("retry");
    assert!(applied, "the retry is queued");
    let attempt =
        claim_next_run::<FakeHost>(store, &lease, &BTreeMap::new(), Some((location_id, TARGET)))
            .await
            .expect("claim")
            .expect("the person's attempt is ready while marts waits for it");
    (
        retry,
        (
            attempt.request.run_id,
            attempt.request.member_attempt,
            attempt.request.selection.into_iter().collect(),
        ),
    )
}

/// A person's member retries the group refuses: of a member that hasn't started, of a job outside the group, of unfinished nodes of a member that left none, and of a group run that ended; then how many staging attempts the group has.
pub(crate) async fn refused_member_retries(store: &ControlStore) -> (Vec<String>, usize) {
    use dagnet_server::runs::models::RetryMemberScope;

    let (lease, location_id, group, staging, (context, administrator)) =
        staging_three_nodes(store).await;
    let credentials = (&context, administrator);
    let unfinished = RetryMemberScope::UnfinishedNodes;
    let mut refusals = Vec::new();
    for job in ["marts_job", "inventory_job"] {
        let refused = retry_member(store, credentials, (group, job, unfinished)).await;
        refusals.push(refused.expect_err("refused"));
    }
    finish(store, &staging, (NodeOutcome::Success, RunOutcome::Success)).await;
    advance(store, &lease, location_id).await;
    let refused = retry_member(store, credentials, (group, "staging_job", unfinished)).await;
    refusals.push(refused.expect_err("refused"));
    let marts = next_member(store, &lease, location_id).await;
    finish(store, &marts, (NodeOutcome::Success, RunOutcome::Success)).await;
    for _ in 0..2 {
        advance(store, &lease, location_id).await;
    }
    let whole = RetryMemberScope::WholeJob;
    let refused = retry_member(store, credentials, (group, "staging_job", whole)).await;
    refusals.push(refused.expect_err("refused"));
    let attempts = rows(
        store,
        "SELECT run_id FROM {prefix}runs WHERE parent_run_id=$1 AND job_key='staging_job'",
        vec![Parameter::Id(group)],
    )
    .await;
    (refusals, attempts.len())
}

/// Staging, running, builds customers; a person retries it with `scope`, the running attempt ends cancelled when asked to stop, the person's attempt succeeds, then marts does.
pub(crate) async fn retry_a_running_member(
    store: &ControlStore,
    scope: dagnet_server::runs::models::RetryMemberScope,
) -> RunningRetryOutcome {
    let (lease, location_id, group, staging, (context, administrator)) =
        staging_three_nodes(store).await;
    report(store, &staging, FakeChange::Started).await;
    report(
        store,
        &staging,
        node_finished("customers", NodeOutcome::Success),
    )
    .await;
    let (retry, applied) = retry_member(
        store,
        (&context, administrator),
        (group, "staging_job", scope),
    )
    .await
    .expect("retry the running member");
    let stopping = rows(
        store,
        "SELECT status, cancel_requested_at FROM {prefix}runs WHERE run_id=$1",
        vec![Parameter::Id(staging.request.run_id)],
    )
    .await;
    report(store, &staging, member_finished(RunOutcome::Cancelled)).await;
    let attempt = next_member(store, &lease, location_id).await;
    finish(store, &attempt, (NodeOutcome::Success, RunOutcome::Success)).await;
    let dependent = next_member(store, &lease, location_id).await;
    finish(
        store,
        &dependent,
        (NodeOutcome::Success, RunOutcome::Success),
    )
    .await;
    for _ in 0..2 {
        advance(store, &lease, location_id).await;
    }
    let ended = rows(
        store,
        "SELECT status FROM {prefix}runs WHERE run_id=$1",
        vec![Parameter::Id(group)],
    )
    .await;
    RunningRetryOutcome {
        applied,
        stopping: (
            stopping[0]["status"]
                .as_str()
                .unwrap_or_default()
                .to_owned(),
            !stopping[0]["cancel_requested_at"].is_null(),
        ),
        attempt: (
            attempt.request.run_id == retry,
            attempt.request.rerun_of_run_id == Some(staging.request.run_id),
            attempt.request.member_attempt,
            attempt.request.selection.into_iter().collect(),
        ),
        dependent: dependent.request.job_key.unwrap_or_default(),
        group: ended[0]["status"].as_str().unwrap_or_default().to_owned(),
    }
}

/// A group run whose `staging_job_retried_later` member retries once, 15 minutes after it fails, with `marts_job` after it: staging fails, then a person retries it while its automatic retry waits out the delay, twice with the same request. What the replacement did, once the person's attempt and then marts succeeded.
pub(crate) async fn replace_a_waiting_retry(store: &ControlStore) -> ReplacedRetryOutcome {
    use crate::runs::claims_helpers::listed_runs;
    use dagnet_server::groups::models::QueueWait;
    use dagnet_server::runs::main::requests::member_retry_in::member_retry_in;
    use dagnet_server::runs::models::{RetryMemberRequest, RetryMemberScope};
    use dagnet_server::runs::types::RunsListing;

    const STAGING: &str = "staging_job_retried_later";
    let (lease, (location_id, snapshot_id), (context, administrator)) = setup(store).await;
    let members: [GroupMember<'_>; 2] = [
        (STAGING, &["customers", "inventory", "products"]),
        ("marts_job", &["orders"]),
    ];
    let declaration = json!({"jobs": {STAGING: [], "marts_job": [STAGING]}});
    let group = queue_group(store, (location_id, snapshot_id), (declaration, &members)).await;
    let staging = next_member(store, &lease, location_id).await;
    finish(store, &staging, (NodeOutcome::Failed, RunOutcome::Failed)).await;
    advance(store, &lease, location_id).await;
    let automatic = Uuid::new_v5(&staging.request.run_id, b"retry");
    let request = RetryMemberRequest {
        run_id: Uuid::now_v7(),
        job_group_run_id: group.run_id,
        job_key: STAGING.into(),
        scope: RetryMemberScope::UnfinishedNodes,
        reason: "Retried from the web UI".into(),
    };
    let mut applied = Vec::new();
    for _ in 0..2 {
        let (transaction, new) =
            member_retry_in::<FakeHost>(store, (&context, administrator), &request)
                .await
                .expect("retry");
        commit(transaction).await.expect("commit");
        applied.push(new);
    }
    let (queued, _) = listed_runs(store, location_id, RunsListing::Queue(20)).await;
    let attempts: Vec<(Uuid, Option<Uuid>, Option<u8>)> = queued
        .iter()
        .filter(|record| record.request_json.job_key.as_deref() == Some(STAGING))
        .map(|record| {
            let request = &record.request_json;
            (
                request.run_id,
                request.rerun_of_run_id,
                request.member_attempt,
            )
        })
        .collect();
    let marts_waits = queued
        .iter()
        .find(|record| record.request_json.job_key.as_deref() == Some("marts_job"))
        .and_then(|record| record.queue.as_ref())
        .map(|queue| queue.waits.clone())
        .unwrap_or_default();
    let automatic_status = rows(
        store,
        "SELECT status FROM {prefix}runs WHERE run_id=$1",
        vec![Parameter::Id(automatic)],
    )
    .await;
    let attempt =
        claim_next_run::<FakeHost>(store, &lease, &BTreeMap::new(), Some((location_id, TARGET)))
            .await
            .expect("claim the person's attempt")
            .expect("due at once");
    let person = (attempt.request.run_id, attempt.request.retry.is_none());
    finish(store, &attempt, (NodeOutcome::Success, RunOutcome::Success)).await;
    let dependent = next_member(store, &lease, location_id).await;
    finish(
        store,
        &dependent,
        (NodeOutcome::Success, RunOutcome::Success),
    )
    .await;
    for _ in 0..2 {
        advance(store, &lease, location_id).await;
    }
    let ended = rows(
        store,
        "SELECT status FROM {prefix}runs WHERE run_id=$1",
        vec![Parameter::Id(group.run_id)],
    )
    .await;
    let expected_wait = QueueWait::UpstreamJob {
        run_id: request.run_id,
        job_key: STAGING.into(),
        attempt: Some(2),
    };
    ReplacedRetryOutcome {
        applied,
        queued_attempts: attempts,
        expected_attempts: vec![(request.run_id, Some(automatic), Some(2))],
        automatic: automatic_status[0]["status"]
            .as_str()
            .unwrap_or_default()
            .to_owned(),
        marts_waits_for_the_person: marts_waits == vec![expected_wait],
        person_attempt_first: person == (request.run_id, true),
        group: ended[0]["status"].as_str().unwrap_or_default().to_owned(),
    }
}

/// Staging runs; a person retries the whole job `retries` times, each attempt before it letting go of its nodes as cancelled without ending, and the last attempt succeeds. Then marts succeeds, the scheduler advances, only the first stopped attempt ends cancelled and the scheduler advances again: the group's status before and after that attempt ended.
pub(crate) async fn group_outlived_by_a_stopped_attempt(
    store: &ControlStore,
    retries: usize,
) -> (String, String) {
    use dagnet_server::runs::models::RetryMemberScope;

    let (lease, location_id, group, staging, (context, administrator)) =
        staging_three_nodes(store).await;
    report(store, &staging, FakeChange::Started).await;
    let mut latest: Option<FakeClaim> = None;
    for _ in 0..retries {
        let (retry, applied) = retry_member(
            store,
            (&context, administrator),
            (group, "staging_job", RetryMemberScope::WholeJob),
        )
        .await
        .expect("retry the running member");
        assert!(
            applied,
            "the retry is queued while the attempt before it runs"
        );
        let running = latest.as_ref().unwrap_or(&staging);
        for node in &running.request.selection {
            report(store, running, node_finished(node, NodeOutcome::Cancelled)).await;
        }
        let next = next_member(store, &lease, location_id).await;
        assert_eq!(next.request.run_id, retry, "the person's retry runs next");
        report(store, &next, FakeChange::Started).await;
        latest = Some(next);
    }
    let running = latest.as_ref().unwrap_or(&staging);
    for node in &running.request.selection {
        report(store, running, node_finished(node, NodeOutcome::Success)).await;
    }
    report(store, running, member_finished(RunOutcome::Success)).await;
    let dependent = next_member(store, &lease, location_id).await;
    finish(
        store,
        &dependent,
        (NodeOutcome::Success, RunOutcome::Success),
    )
    .await;
    let status = || async {
        let row = rows(
            store,
            "SELECT status FROM {prefix}runs WHERE run_id=$1",
            vec![Parameter::Id(group)],
        )
        .await;
        row[0]["status"].as_str().unwrap_or_default().to_owned()
    };
    for _ in 0..2 {
        advance(store, &lease, location_id).await;
    }
    let while_running = status().await;
    report(store, &staging, member_finished(RunOutcome::Cancelled)).await;
    for _ in 0..2 {
        advance(store, &lease, location_id).await;
    }
    (while_running, status().await)
}

/// A job run of `orders_retried_twice`, whose policy retries it twice at once, fails each try; then a run of `inventory_retried_hourly`, whose policy retries it an hour after, fails, and an operator cancels its waiting retry.
pub(crate) async fn retry_job_runs(store: &ControlStore) -> JobRetryOutcome {
    use crate::runs::claims_helpers::listed_runs;
    use dagnet_server::groups::models::QueueWait;
    use dagnet_server::runs::types::RunsListing;

    let (lease, (location_id, snapshot_id), (context, _)) = setup(store).await;
    let scope = Some((location_id, TARGET));
    let claim = || async {
        claim_next_run::<FakeHost>(store, &lease, &BTreeMap::new(), scope)
            .await
            .expect("claim")
    };
    let source = FakeRequest {
        job_key: Some("orders_retried_twice".into()),
        ..fake_request((location_id, snapshot_id), 1, 0, &["customers", "orders"])
    };
    queue_fake(store, std::slice::from_ref(&source)).await;
    let mut chain = Vec::new();
    for _ in 0..3 {
        let Some(run) = claim().await else {
            break;
        };
        chain.push((
            run.request.run_id,
            run.request.rerun_of_run_id,
            run.request.chain_run_id,
            run.request.retry.map(|retry| retry.attempt),
        ));
        finish(store, &run, (NodeOutcome::Failed, RunOutcome::Failed)).await;
    }
    let spent = claim().await.is_none();
    let delayed = FakeRequest {
        job_key: Some("inventory_retried_hourly".into()),
        ..fake_request((location_id, snapshot_id), 2, 0, &["inventory"])
    };
    queue_fake(store, std::slice::from_ref(&delayed)).await;
    let run = claim().await.expect("inventory run");
    finish(store, &run, (NodeOutcome::Failed, RunOutcome::Failed)).await;
    let early = claim().await.is_none();
    let (queued, _) = listed_runs(store, location_id, RunsListing::Queue(20)).await;
    let waiting: Vec<(Uuid, Vec<QueueWait>)> = queued
        .iter()
        .map(|record| {
            let waits = record.queue.as_ref().map(|queue| queue.waits.clone());
            (record.run_id, waits.unwrap_or_default())
        })
        .collect();
    let cancel = crate::runs::test_types::FakeChangeRequest {
        event_id: Uuid::now_v7(),
        run_id: waiting[0].0,
        claim_id: None,
        change: FakeChange::CancelRequested {
            actor: context.actor.clone(),
            reason: "stop retrying".into(),
        },
    };
    apply(store, RunAuthority::Operator(&context), &cancel)
        .await
        .expect("cancel the pending retry");
    let inventory = rows(
        store,
        "SELECT status FROM {prefix}runs WHERE job_key='inventory_retried_hourly' ORDER BY queued_at DESC, run_id DESC",
        Vec::new(),
    )
    .await;
    JobRetryOutcome {
        source: source.run_id,
        chain,
        spent,
        delayed_waits: waiting
            .into_iter()
            .map(|(_, waits)| {
                waits
                    .into_iter()
                    .map(|wait| {
                        let wait = serde_json::to_value(wait).expect("wait");
                        format!(
                            "{} {}",
                            wait["kind"].as_str().unwrap_or_default(),
                            wait["attempt"]
                        )
                    })
                    .collect()
            })
            .collect(),
        early,
        inventory: inventory
            .iter()
            .map(|row| row["status"].as_str().unwrap_or_default().to_owned())
            .collect(),
    }
}

/// A group of `load_customers` and `load_inventory`, each needing the one slot of a `warehouse` job concurrency limit with a limit of one, which the group holds for them: the members claimed in three tries, the slots held by job concurrency limit then, and the jobs claimed once the first succeeded.
pub(crate) async fn members_sharing_one_slot(
    store: &ControlStore,
) -> (usize, BTreeMap<String, i64>, Vec<String>) {
    use dagnet_server::declarations::models::JobConcurrencySlots;
    use std::num::NonZeroU32;

    let (lease, (location_id, snapshot_id), _) = setup(store).await;
    let members: [GroupMember<'_>; 2] = [
        ("load_customers", &["customers"]),
        ("load_inventory", &["inventory"]),
    ];
    let declaration = json!({"jobs": {"load_customers": [], "load_inventory": []}});
    let one = NonZeroU32::MIN;
    let job_concurrency_limits = BTreeMap::from([(
        "warehouse".to_owned(),
        JobConcurrencySlots {
            amount: one,
            limit: one,
        },
    )]);
    queue_group_with(
        store,
        (location_id, snapshot_id),
        (1, declaration, &members),
        &job_concurrency_limits,
    )
    .await;
    let limits = BTreeMap::from([("warehouse".to_owned(), one)]);
    let dispatch = Some((location_id, TARGET));
    advance_groups::<FakeHost>(store, &lease, (&limits, (location_id, TARGET)))
        .await
        .expect("admit group");
    let mut claimed = Vec::new();
    for _ in 0..3 {
        claimed.extend(
            claim_next_run::<FakeHost>(store, &lease, &limits, dispatch)
                .await
                .expect("claim"),
        );
    }
    let together = claimed.len();
    let slots = rows(
        store,
        "SELECT group_key, COUNT(*) AS held FROM {prefix}concurrency_slots GROUP BY group_key",
        Vec::new(),
    )
    .await
    .into_iter()
    .map(|row| {
        (
            row["group_key"]
                .as_str()
                .and_then(|key| key.rsplit('/').next())
                .unwrap_or_default()
                .to_owned(),
            row["held"].as_i64().unwrap_or_default(),
        )
    })
    .collect();
    finish(
        store,
        &claimed[0],
        (NodeOutcome::Success, RunOutcome::Success),
    )
    .await;
    claimed.extend(
        claim_next_run::<FakeHost>(store, &lease, &limits, dispatch)
            .await
            .expect("claim after finish"),
    );
    let mut jobs: Vec<String> = claimed
        .iter()
        .map(|claim| claim.request.job_key.clone().unwrap_or_default())
        .collect();
    jobs.sort_unstable();
    (together, slots, jobs)
}

/// The members a run process claims now, by job.
async fn claim_ready(
    store: &ControlStore,
    lease: &SchedulerLease,
    location_id: Uuid,
) -> BTreeMap<String, FakeClaim> {
    advance(store, lease, location_id).await;
    let mut claimed = BTreeMap::new();
    for _ in 0..3 {
        let Some(claim) =
            claim_next_run::<FakeHost>(store, lease, &BTreeMap::new(), Some((location_id, TARGET)))
                .await
                .expect("claim")
        else {
            break;
        };
        claimed.insert(claim.request.job_key.clone().unwrap_or_default(), claim);
    }
    claimed
}

/// A group whose `orders_job` runs after `staging_job` and doesn't wait for `products_job`: the jobs claimed first, whether orders waited while only products had failed, and what orders records of products once it starts, with products' run ID.
pub(crate) async fn member_not_waiting_for_one(
    store: &ControlStore,
) -> (
    Vec<String>,
    bool,
    Vec<dagnet_server::group_outcomes::models::NotWaitedFor>,
    Uuid,
) {
    let (lease, (location_id, snapshot_id), _) = setup(store).await;
    let members: [GroupMember<'_>; 3] = [
        ("staging_job", &["customers"]),
        ("products_job", &["products"]),
        ("orders_job", &["orders"]),
    ];
    let declaration = json!({
        "jobs": {"staging_job": [], "products_job": [], "orders_job": ["staging_job"]},
        "not_waited_for": {"orders_job": ["products_job"]},
    });
    queue_group(store, (location_id, snapshot_id), (declaration, &members)).await;
    let mut first = claim_ready(store, &lease, location_id).await;
    let jobs: Vec<String> = first.keys().cloned().collect();
    let products = first.remove("products_job").expect("products_job claimed");
    finish(store, &products, (NodeOutcome::Failed, RunOutcome::Failed)).await;
    let waited = claim_ready(store, &lease, location_id).await.is_empty();
    let staging = first.remove("staging_job").expect("staging_job claimed");
    finish(store, &staging, (NodeOutcome::Success, RunOutcome::Success)).await;
    let orders = claim_ready(store, &lease, location_id)
        .await
        .remove("orders_job")
        .expect("the failed products_job, excluded, doesn't hold orders_job back");
    let family = run_family(store, (location_id, TARGET), (orders.request.run_id, None)).await;
    let recorded = family
        .runs
        .into_iter()
        .find(|run| run.run_id == orders.request.run_id)
        .expect("orders_job listed")
        .not_waited_for;
    (jobs, waited, recorded, products.request.run_id)
}

/// A run of `chain_retried`, whose policy retries it once at once, over customers, inventory and orders: it starts, an operator asks it to cancel `cancel_requests` times, its nodes end as `outcomes` in that order and it ends as `run_outcome`. The nodes of the retry claimed next, if any.
pub(crate) async fn retried_after_cancels(
    store: &ControlStore,
    (outcomes, run_outcome, cancel_requests): ([NodeOutcome; 3], RunOutcome, usize),
) -> Vec<String> {
    let (lease, (location_id, snapshot_id), (context, _)) = setup(store).await;
    let source = FakeRequest {
        job_key: Some("chain_retried".into()),
        ..fake_request(
            (location_id, snapshot_id),
            1,
            0,
            &["customers", "inventory", "orders"],
        )
    };
    queue_fake(store, std::slice::from_ref(&source)).await;
    let scope = Some((location_id, TARGET));
    let claim = claim_next_run::<FakeHost>(store, &lease, &BTreeMap::new(), scope)
        .await
        .expect("claim")
        .expect("source run");
    report(store, &claim, FakeChange::Started).await;
    for _ in 0..cancel_requests {
        let cancel = crate::runs::test_types::FakeChangeRequest {
            event_id: Uuid::now_v7(),
            run_id: source.run_id,
            claim_id: None,
            change: FakeChange::CancelRequested {
                actor: context.actor.clone(),
                reason: "Stop".into(),
            },
        };
        apply(store, RunAuthority::Operator(&context), &cancel)
            .await
            .expect("cancel");
    }
    for (node, outcome) in source.selection.iter().zip(outcomes) {
        report(store, &claim, node_finished(node, outcome)).await;
    }
    report(store, &claim, member_finished(run_outcome)).await;
    claim_next_run::<FakeHost>(store, &lease, &BTreeMap::new(), scope)
        .await
        .expect("look for a retry")
        .map(|retry| retry.request.selection.into_iter().collect())
        .unwrap_or_default()
}

/// A group of `members`, each a job, its node and the jobs it runs after, whose dependents skip when a job they run after fails, run at a new location with each job in `failing` failing its node: the group's root failures as its run page reads them once the scheduler ended it.
pub(crate) async fn root_failures_after(
    store: &ControlStore,
    members: &[(&str, &str, &[&str])],
    failing: &[&str],
) -> Vec<JobGroupRootFailure> {
    let (lease, (location_id, snapshot_id), _) = setup(store).await;
    let nodes: Vec<[&str; 1]> = members.iter().map(|(_, node, _)| [*node]).collect();
    let group_members: Vec<GroupMember<'_>> = members
        .iter()
        .zip(&nodes)
        .map(|((job, _, _), node)| (*job, node.as_slice()))
        .collect();
    let waits: serde_json::Map<String, Value> = members
        .iter()
        .map(|(job, _, upstream)| ((*job).to_owned(), json!(upstream)))
        .collect();
    let skip: serde_json::Map<String, Value> = members
        .iter()
        .filter(|(_, _, upstream)| !upstream.is_empty())
        .map(|(job, _, _)| ((*job).to_owned(), json!("skip")))
        .collect();
    let declaration = json!({"jobs": waits, "dependency_failure": skip});
    let group = queue_group(
        store,
        (location_id, snapshot_id),
        (declaration, &group_members),
    )
    .await;
    let scope = Some((location_id, TARGET));
    for _ in 0..members.len() {
        advance(store, &lease, location_id).await;
        let claimed = claim_next_run::<FakeHost>(store, &lease, &BTreeMap::new(), scope)
            .await
            .expect("claim member");
        for claim in claimed.into_iter() {
            let job = claim.request.job_key.clone().expect("member job");
            let outcome = [
                (NodeOutcome::Success, RunOutcome::Success),
                (NodeOutcome::Failed, RunOutcome::Failed),
            ][usize::from(failing.contains(&job.as_str()))];
            finish(store, &claim, outcome).await;
        }
    }
    for _ in 0..members.len() {
        advance(store, &lease, location_id).await;
    }
    let transaction = begin(store, TransactionMode::Read).await.expect("begin");
    let (transaction, read) = root_failures::<FakeHost>(transaction, group.run_id)
        .await
        .expect("root failures");
    commit(transaction).await.expect("commit");
    read
}

/// Each member claimable now in the location, after one scheduler pass, sorted by job.
async fn claimable_members(
    store: &ControlStore,
    lease: &SchedulerLease,
    location_id: Uuid,
) -> Vec<String> {
    advance(store, lease, location_id).await;
    let scope = Some((location_id, TARGET));
    let mut claimed = Vec::new();
    for _ in 0..3 {
        let Some(claim) = claim_next_run::<FakeHost>(store, lease, &BTreeMap::new(), scope)
            .await
            .expect("claim member")
        else {
            break;
        };
        claimed.push(claim.request.job_key.clone().expect("member job"));
    }
    claimed.sort_unstable();
    claimed
}

/// The dependency group, its `member` not before `time` of day in UTC and `marts_job` running whatever `staging_job` did, started by `origin` `due_minutes_ago` minutes ago and queued at a new location: the scheduler's lease and the location.
async fn not_before_group(
    store: &ControlStore,
    (member, time): (&str, &str),
    (origin, due_minutes_ago): (dagnet_server::runs::models::RunOrigin, i64),
) -> (SchedulerLease, Uuid) {
    let (lease, (location_id, snapshot_id), _) = setup(store).await;
    let members: [GroupMember<'_>; 3] = [
        ("staging_job", &["customers"]),
        ("marts_job", &["orders"]),
        ("inventory_job", &["inventory"]),
    ];
    let declaration = json!({
        "jobs": {"staging_job": [], "marts_job": ["staging_job"], "inventory_job": []},
        "dependency_failure": {"marts_job": "run"},
        "not_before": {member: {"time": time, "timezone": "UTC"}},
    });
    let declaration: JobGroupDefinition<()> =
        serde_json::from_value(declaration).expect("group declaration");
    let group = FakeRequest {
        job_key: Some("nightly_group".into()),
        group: Some(declaration),
        exclusive: true,
        origin: Some(origin),
        ..fake_request((location_id, snapshot_id), 1, 0, &[])
    };
    let members: Vec<FakeRequest> = members
        .iter()
        .map(|(job, nodes)| FakeRequest {
            run_id: Uuid::new_v5(&group.run_id, job.as_bytes()),
            job_key: Some((*job).into()),
            parent_run_id: Some(group.run_id),
            origin: Some(origin),
            ..fake_request((location_id, snapshot_id), 0, 0, nodes)
        })
        .collect();
    queue_fake(store, std::slice::from_ref(&group)).await;
    queue_fake(store, &members).await;
    rows(
        store,
        "UPDATE {prefix}runs SET queued_at=$2 WHERE run_id=$1",
        vec![
            Parameter::Id(group.run_id),
            Parameter::Time(chrono::Utc::now() - chrono::TimeDelta::minutes(due_minutes_ago)),
        ],
    )
    .await;
    (lease, location_id)
}

/// The dependency group with `staging_job` not before `time`, started by `origin` `due_minutes_ago` minutes ago: the members claimable at once, and `staging_job`'s `not_before` waits in the location's queue, each its time, zone and the minutes until it is due.
pub(crate) async fn members_before_their_time(
    store: &ControlStore,
    time: &str,
    started: (dagnet_server::runs::models::RunOrigin, i64),
) -> (Vec<String>, Vec<(String, String, i64)>) {
    use crate::runs::claims_helpers::listed_runs;
    use dagnet_server::runs::types::RunsListing;

    let (lease, location_id) = not_before_group(store, ("staging_job", time), started).await;
    let claimed = claimable_members(store, &lease, location_id).await;
    let (queued, _) = listed_runs(store, location_id, RunsListing::Queue(20)).await;
    let now = chrono::Utc::now();
    let waits = queued
        .iter()
        .filter(|record| record.request_json.job_key.as_deref() == Some("staging_job"))
        .filter_map(|record| record.queue.as_ref())
        .flat_map(|queue| queue.waits.iter())
        .map(|wait| serde_json::to_value(wait).expect("wait"))
        .filter(|wait| wait["kind"] == "not_before")
        .map(|wait| {
            let due_at: chrono::DateTime<chrono::Utc> =
                serde_json::from_value(wait["due_at"].clone()).expect("due time");
            (
                wait["time"].as_str().expect("time").to_owned(),
                wait["timezone"].as_str().expect("zone").to_owned(),
                (due_at - now).num_minutes(),
            )
        })
        .collect();
    (claimed, waits)
}

/// The dependency group with `marts_job` not before half an hour from now, started by a schedule half an hour ago, `staging_job` ending with `staging`: the members claimable once it ended.
pub(crate) async fn members_after_upstream(
    store: &ControlStore,
    staging: (NodeOutcome, RunOutcome),
) -> Vec<String> {
    let time = (chrono::Utc::now() + chrono::TimeDelta::minutes(30))
        .format("%H:%M")
        .to_string();
    let (lease, location_id) = not_before_group(
        store,
        ("marts_job", &time),
        (dagnet_server::runs::models::RunOrigin::Schedule, 30),
    )
    .await;
    let first = next_member(store, &lease, location_id).await;
    finish(store, &first, staging).await;
    claimable_members(store, &lease, location_id).await
}

/// A plain run of `inventory` at `physical_priority`, then a group run at `parent_priority` whose one member builds `orders`, both taking the location's one `warehouse` slot: the node each claim builds, in claim order, the slots held at each claim, the statuses once both ended, and the slots held then.
pub(crate) async fn mixed_admission_order(
    store: &ControlStore,
    (physical_priority, parent_priority): (i64, i64),
) -> (Vec<String>, Vec<i64>, Vec<String>, i64) {
    use dagnet_server::declarations::models::JobConcurrencySlots;
    use std::num::NonZeroU32;

    let (lease, (location_id, snapshot_id), _) = setup(store).await;
    let one = NonZeroU32::MIN;
    let job_concurrency_limits = BTreeMap::from([(
        "warehouse".to_owned(),
        JobConcurrencySlots {
            amount: one,
            limit: NonZeroU32::new(100).expect("limit"),
        },
    )]);
    let physical = FakeRequest {
        job_concurrency_limits: job_concurrency_limits.clone(),
        ..fake_request(
            (location_id, snapshot_id),
            900,
            physical_priority,
            &["inventory"],
        )
    };
    queue_fake(store, std::slice::from_ref(&physical)).await;
    let declaration: JobGroupDefinition<()> =
        serde_json::from_value(json!({"jobs": {"stage": []}})).expect("group declaration");
    let group = FakeRequest {
        job_key: Some("daily".into()),
        group: Some(declaration),
        exclusive: true,
        job_concurrency_limits: job_concurrency_limits.clone(),
        ..fake_request((location_id, snapshot_id), 100, parent_priority, &[])
    };
    let member = FakeRequest {
        run_id: Uuid::new_v5(&group.run_id, b"stage"),
        job_key: Some("stage".into()),
        parent_run_id: Some(group.run_id),
        ..fake_request((location_id, snapshot_id), 0, 0, &["orders"])
    };
    queue_fake(store, std::slice::from_ref(&group)).await;
    queue_fake(store, std::slice::from_ref(&member)).await;
    let limits = BTreeMap::from([("warehouse".to_owned(), one)]);
    let scope = (location_id, TARGET);
    let (mut built, mut held) = (Vec::new(), Vec::new());
    for _ in 0..2 {
        advance_groups::<FakeHost>(store, &lease, (&limits, scope))
            .await
            .expect("advance");
        let claim = claim_next_run::<FakeHost>(store, &lease, &limits, Some(scope))
            .await
            .expect("claim")
            .expect("a run is claimable");
        built.extend(claim.request.selection.iter().cloned());
        held.push(warehouse_slots(store).await);
        finish(store, &claim, (NodeOutcome::Success, RunOutcome::Success)).await;
    }
    advance_groups::<FakeHost>(store, &lease, (&limits, scope))
        .await
        .expect("finish the group");
    let statuses = rows(
        store,
        "SELECT status FROM {prefix}runs WHERE parent_run_id IS NULL ORDER BY run_id",
        Vec::new(),
    )
    .await
    .into_iter()
    .map(|row| row["status"].as_str().expect("status").to_owned())
    .collect();
    (built, held, statuses, warehouse_slots(store).await)
}

/// The `warehouse` slots runs hold now.
async fn warehouse_slots(store: &ControlStore) -> i64 {
    rows(
        store,
        "SELECT COUNT(*) AS held FROM {prefix}concurrency_slots WHERE group_key LIKE '%/warehouse'",
        Vec::new(),
    )
    .await[0]["held"]
        .as_i64()
        .unwrap_or_default()
}

/// A one-member group run queued at each of two locations, the first's member taking a job concurrency limit the server sets no limit for, dispatched for the second location only: whether the claimed member is the second's, the statuses of each location's runs once the scheduler ended what it could, and the slots held then.
pub(crate) async fn dispatch_past_an_unserved_group(
    store: &ControlStore,
) -> (bool, [Vec<String>; 2], i64) {
    use crate::location_helpers::create_location;
    use crate::runs::claims_helpers::published_snapshot;
    use dagnet_server::declarations::models::JobConcurrencySlots;
    use dagnet_server::runs::models::RunDispatch;
    use std::collections::BTreeSet;
    use std::num::NonZeroU32;

    let (lease, (unserved, unserved_snapshot), _) = setup(store).await;
    let served = create_location(store, "returns", "orders-admin")
        .await
        .expect("served location");
    let served_snapshot = published_snapshot(store, (served, TARGET)).await;
    let members: [GroupMember<'_>; 1] = [("stage", &["orders"])];
    let declaration = json!({"jobs": {"stage": []}});
    let job_concurrency_limits = BTreeMap::from([(
        "inventory_limit".to_owned(),
        JobConcurrencySlots {
            amount: NonZeroU32::MIN,
            limit: NonZeroU32::MIN,
        },
    )]);
    queue_group_with(
        store,
        (unserved, unserved_snapshot),
        (1, declaration.clone(), &members),
        &job_concurrency_limits,
    )
    .await;
    queue_group_with(
        store,
        (served, served_snapshot),
        (2, declaration, &members),
        &BTreeMap::new(),
    )
    .await;
    let limits = BTreeMap::new();
    let eligible = BTreeSet::from([(served, TARGET.to_owned())]);
    let dispatch = RunDispatch {
        scope: Some((served, TARGET)),
        eligible: Some(&eligible),
    };
    advance_groups::<FakeHost>(store, &lease, (&limits, dispatch))
        .await
        .expect("the served group advances");
    let claim = claim_next_run::<FakeHost>(store, &lease, &limits, dispatch)
        .await
        .expect("dispatch")
        .expect("the served member is claimable");
    let claimed_served = claim.request.location_id == served;
    finish(store, &claim, (NodeOutcome::Success, RunOutcome::Success)).await;
    advance_groups::<FakeHost>(store, &lease, (&limits, dispatch))
        .await
        .expect("the served group ends");
    let mut statuses = [Vec::new(), Vec::new()];
    for (index, location) in [unserved, served].into_iter().enumerate() {
        statuses[index] = rows(
            store,
            "SELECT status FROM {prefix}runs WHERE location_id=$1 ORDER BY run_id",
            vec![Parameter::Id(location)],
        )
        .await
        .into_iter()
        .map(|row| row["status"].as_str().expect("status").to_owned())
        .collect();
    }
    let held = rows(
        store,
        "SELECT COUNT(*) AS held FROM {prefix}concurrency_slots",
        Vec::new(),
    )
    .await[0]["held"]
        .as_i64()
        .unwrap_or_default();
    (claimed_served, statuses, held)
}

/// An older group run whose one member builds `orders` and a newer one whose member builds `inventory`, each group taking its own one-slot job concurrency limit and allowed to overlap, behind a higher-priority plain run holding the older group's job concurrency limit: in order, the plain run claimed first, the older and newer groups' statuses after one scheduler pass, each member claimed next as its group's run number and its nodes, and every run's status and the slots held once all ended.
pub(crate) async fn overlap_past_a_blocked_group(
    store: &ControlStore,
) -> (
    u128,
    [String; 2],
    Vec<(u128, Vec<String>)>,
    Vec<String>,
    i64,
) {
    use dagnet_server::declarations::models::JobConcurrencySlots;
    use std::num::NonZeroU32;

    let (lease, scope, _) = setup(store).await;
    let one = NonZeroU32::MIN;
    let job_concurrency_limit = |name: &str, limit: NonZeroU32| {
        BTreeMap::from([(name.to_owned(), JobConcurrencySlots { amount: one, limit })])
    };
    let hundred = NonZeroU32::new(100).expect("limit");
    let group = |number: u128, node: &'static str, job_concurrency_limits| {
        let declaration: JobGroupDefinition<()> =
            serde_json::from_value(json!({"jobs": {"stage": []}})).expect("group declaration");
        let parent = FakeRequest {
            job_key: Some("daily".into()),
            group: Some(declaration),
            job_concurrency_limits,
            ..fake_request(scope, number, 1, &[])
        };
        let member = FakeRequest {
            run_id: Uuid::new_v5(&parent.run_id, b"stage"),
            job_key: Some("stage".into()),
            parent_run_id: Some(parent.run_id),
            ..fake_request(scope, 0, 0, &[node])
        };
        [parent, member]
    };
    queue_fake(
        store,
        &group(
            2000,
            "orders",
            job_concurrency_limit("orders_limit", hundred),
        ),
    )
    .await;
    queue_fake(
        store,
        &group(
            1000,
            "inventory",
            job_concurrency_limit("inventory_limit", one),
        ),
    )
    .await;
    let physical = FakeRequest {
        job_concurrency_limits: job_concurrency_limit("orders_limit", hundred),
        ..fake_request(scope, 3000, 10, &["products"])
    };
    queue_fake(store, std::slice::from_ref(&physical)).await;
    let limits = BTreeMap::from([
        ("orders_limit".to_owned(), one),
        ("inventory_limit".to_owned(), one),
    ]);
    let dispatch = (scope.0, TARGET);
    let blocker = claim_next_run::<FakeHost>(store, &lease, &limits, Some(dispatch))
        .await
        .expect("claim")
        .expect("the plain run goes first");
    advance_groups::<FakeHost>(store, &lease, (&limits, dispatch))
        .await
        .expect("advance");
    let status = |number: u128| async move {
        rows(
            store,
            "SELECT status FROM {prefix}runs WHERE run_id=$1",
            vec![Parameter::Id(Uuid::from_u128(number))],
        )
        .await[0]["status"]
            .as_str()
            .expect("status")
            .to_owned()
    };
    let passed = [status(2000).await, status(1000).await];
    let mut members = Vec::new();
    for ended in [None, Some(&blocker)] {
        for claim in ended.into_iter() {
            finish(store, claim, (NodeOutcome::Success, RunOutcome::Success)).await;
        }
        advance_groups::<FakeHost>(store, &lease, (&limits, dispatch))
            .await
            .expect("advance");
        let member = claim_next_run::<FakeHost>(store, &lease, &limits, Some(dispatch))
            .await
            .expect("claim")
            .expect("a member is claimable");
        members.push((
            member.request.parent_run_id.expect("group").as_u128(),
            member.request.selection.iter().cloned().collect(),
        ));
        finish(store, &member, (NodeOutcome::Success, RunOutcome::Success)).await;
        advance_groups::<FakeHost>(store, &lease, (&limits, dispatch))
            .await
            .expect("advance");
    }
    let statuses = rows(
        store,
        "SELECT status FROM {prefix}runs ORDER BY run_id",
        Vec::new(),
    )
    .await
    .into_iter()
    .map(|row| row["status"].as_str().expect("status").to_owned())
    .collect();
    let held = rows(
        store,
        "SELECT COUNT(*) AS held FROM {prefix}concurrency_slots",
        Vec::new(),
    )
    .await[0]["held"]
        .as_i64()
        .unwrap_or_default();
    (
        blocker.request.run_id.as_u128(),
        passed,
        members,
        statuses,
        held,
    )
}
