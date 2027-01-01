//! The candidate checkout, constrained by the group and the retrying person.
use crate::access::models::Action;
use crate::api::models::DefaultRole;
use crate::groups::models::{DependencyFailure, RunStatus};
use crate::runs::models::{JobGroupContext, RetryMemberScope};
use crate::runs::types::RunHost;
use crate::scheduler::models::{AssetRun, AssetRunHost, RetryPlan};
use crate::snapshots::main::read_current_record::read_current_record;
use dagnet_auth::access::main::decisions::{
    decide_grant::decide_grant, person_role_rows::person_role_rows,
};
use dagnet_auth::access::models::{GrantDecision, PermissionScope};
use dagnet_store::store::errors::ControlError;
use dagnet_store::store::main::query::query;
use dagnet_store::store::models::{ControlTransaction, Parameter};
use std::collections::{BTreeMap, BTreeSet};
use uuid::Uuid;

/// Read the candidate graph only for a retry, never on ordinary member claims.
async fn required_inputs(
    tx: ControlTransaction,
    (snapshot, parent, settings): (Uuid, &AssetRun, &BTreeMap<String, serde_json::Value>),
    selected: &BTreeSet<String>,
) -> Result<
    (
        ControlTransaction,
        Option<(BTreeSet<String>, BTreeMap<String, serde_json::Value>)>,
    ),
    ControlError,
> {
    let (tx, nodes) = super::manual::asset_nodes(tx, snapshot).await?;
    let parents: BTreeMap<_, _> = nodes.iter().map(|n| (&n.key, &n.depends_on)).collect();
    let mut visit: Vec<_> = selected.iter().collect();
    let mut inputs: BTreeSet<String> = BTreeSet::new();
    while let Some(key) = visit.pop() {
        let Some(upstream) = parents.get(key) else {
            return Ok((tx, None));
        };
        for input in *upstream {
            if inputs.insert(input.clone()) {
                visit.push(input);
            }
        }
    }
    if !inputs.is_subset(&parent.selection) {
        return Ok((tx, None));
    }
    let requests =
        super::manual::selected_resources(nodes, &inputs.union(selected).cloned().collect());
    let (tx, resolved) = super::resources::fit(
        tx,
        parent,
        (snapshot, settings),
        (&parent.selection, requests),
    )
    .await?;
    match resolved {
        Ok(resources) => Ok((tx, Some((inputs, resources)))),
        Err(_) => Ok((tx, None)),
    }
}

pub(crate) async fn candidate(
    tx: ControlTransaction,
    (group, retry, resumed): (&JobGroupContext<AssetRunHost>, &AssetRun, &[AssetRun]),
    (principal, scope): (Uuid, RetryMemberScope),
) -> Result<(ControlTransaction, Option<(RetryPlan, Vec<AssetRun>)>), ControlError> {
    let parent = &group.parent.request_json;
    let (tx, active) = query(tx,
        "SELECT 1 AS active FROM {prefix}runs WHERE parent_run_id=$1 AND run_id<>$2 AND ended_at IS NULL \
         AND (status<>'queued' OR worker_instance IS NOT NULL OR cancel_requested_at IS NOT NULL) LIMIT 1",
        vec![Parameter::Id(parent.run_id), Parameter::Id(retry.rerun_of_run_id.unwrap_or(retry.run_id))]).await?;
    if scope != RetryMemberScope::UnfinishedNodes
        || parent.snapshot.is_some()
        || !group.unreadable.is_empty()
        || !active.is_empty()
    {
        return Ok((tx, None));
    }
    let (tx, current) = read_current_record(tx, (parent.location_id, &parent.target)).await?;
    let Some(current) = current else {
        return Ok((tx, None));
    };
    let snapshot = current.snapshot_id;
    if snapshot == retry.snapshot_id {
        return Ok((tx, None));
    }
    let (tx, Some(generation)) = super::named::generation_of(tx, snapshot).await? else {
        return Err(ControlError::GroupChanged);
    };
    let (tx, definitions) = AssetRunHost::definitions(tx, snapshot).await?;
    let Some((old, new)) = group
        .declaration()
        .zip(definitions.job_groups.get(&parent.job_key))
    else {
        return Ok((tx, None));
    };
    if old.pin_version
        || new.pin_version
        || old.jobs != new.jobs
        || old.dependency_failure != new.dependency_failure
        || !new.start_by.is_empty()
        || !new.not_waited_for.is_empty()
        || !old.start_by.is_empty()
        || !old.not_waited_for.is_empty()
        || old
            .dependency_failure
            .values()
            .any(|f| *f == DependencyFailure::Run)
    {
        return Ok((tx, None));
    }
    let mut pending: BTreeMap<_, _> = group
        .children
        .iter()
        .filter(|c| c.state.status == RunStatus::Queued)
        .map(|c| (&c.request_json.job_key, &c.request_json))
        .collect();
    for run in resumed.iter().chain([retry]) {
        pending.insert(&run.job_key, run);
    }
    let selected: BTreeSet<_> = pending
        .values()
        .flat_map(|r| r.selection.iter().cloned())
        .collect();
    let (tx, inputs) =
        required_inputs(tx, (snapshot, parent, &new.job.settings), &selected).await?;
    let Some((inputs, resolved)) = inputs else {
        return Ok((tx, None));
    };
    let rebuild: BTreeSet<_> = inputs.difference(&selected).cloned().collect();
    let (tx, Some(rows)) = person_role_rows(tx, principal, Some(parent.target.clone())).await?
    else {
        return Err(ControlError::GroupChanged);
    };
    for action in [Action::JobRun, Action::RunRerun] {
        let scope = PermissionScope {
            nodes: inputs.union(&selected).cloned().collect(),
            ..PermissionScope::action(action, Some((parent.location_id, &parent.target)))
        };
        if !matches!(
            decide_grant(&rows, &scope, DefaultRole::None),
            GrantDecision::Granted(_)
        ) {
            return Ok((tx, None));
        }
    }
    let mut runs: Vec<AssetRun> = Vec::new();
    let mut selections: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    let mut covered: BTreeSet<String> = BTreeSet::new();
    for child in &group.children {
        let latest = &child.request_json;
        let key = &latest.job_key;
        let Some((before, after)) = group
            .definitions
            .jobs
            .get(key)
            .zip(definitions.jobs.get(key))
        else {
            return Ok((tx, None));
        };
        let original: BTreeSet<_> = before
            .selection
            .intersection(&parent.selection)
            .cloned()
            .collect();
        if !original.is_subset(&after.selection) {
            return Ok((tx, None));
        }
        let mut selection: BTreeSet<_> = original.intersection(&rebuild).cloned().collect();
        let mut run = if let Some(queued) = pending.get(key) {
            selection.extend(queued.selection.iter().cloned());
            (*queued).clone()
        } else {
            if selection.is_empty() {
                continue;
            }
            if !matches!(child.state.status, RunStatus::Success | RunStatus::Warn) {
                return Ok((tx, None));
            }
            let Some(attempt) = latest.member_attempt.unwrap_or(1).checked_add(1) else {
                return Ok((tx, None));
            };
            AssetRunHost::next_attempt(
                latest,
                (Uuid::new_v5(&retry.run_id, key.as_bytes()), attempt),
                (selection.clone(), selection.clone()),
                Some(&format!("principal:{principal}")),
            )
        };
        if !selection.is_subset(&after.selection) || !covered.is_disjoint(&selection) {
            return Ok((tx, None));
        }
        covered.extend(selection.iter().cloned());
        selections.insert(key.clone(), selection.clone());
        run.write_set = selection
            .iter()
            .filter(|key| key.starts_with("asset:"))
            .cloned()
            .collect();
        run.selection = selection;
        run.snapshot_id = snapshot;
        run.resolved_resources = super::resources::subset(&resolved, &run.selection);
        if !run.no_job_settings {
            run.settings.clone_from(&after.settings);
        }
        run.job_concurrency_limits
            .clone_from(&after.job_concurrency_limits);
        runs.push(run);
    }
    if !inputs.is_subset(&covered) {
        return Ok((tx, None));
    }
    Ok((
        tx,
        Some((
            RetryPlan {
                snapshot_id: snapshot,
                generation,
                rebuild,
                selections,
            },
            runs,
        )),
    ))
}
