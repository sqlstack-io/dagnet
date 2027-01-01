//! Estimate reuse from published graphs and successful attempts without consulting a worker.
use crate::access::main::holds_target_in::holds_target_in;
use crate::access::models::Action;
use crate::api::models::DefaultRole;
use crate::scheduler::_helpers::asset::manual::asset_nodes;
use crate::scheduler::models::{AssetJobRunRequest, AssetNode, RequestedJob, ReuseEstimate};
use dagnet_auth::access::main::decisions::{
    decide_grant::decide_grant, person_role_rows::person_role_rows,
};
use dagnet_auth::access::models::{GrantDecision, PermissionScope};
use dagnet_planner::planner_identity::{
    main::expected_graph_identity_hashes::expected_graph_identity_hashes,
    models::{GraphKey, IdentityGraph, IdentityNode},
};
use dagnet_store::snapshots::constants::DEFAULT;
use dagnet_store::store::{
    errors::ControlError,
    main::query::query,
    models::{ControlTransaction, Parameter as P},
};
use std::collections::{BTreeMap, BTreeSet};
use uuid::Uuid;

type Preview = (
    BTreeMap<String, BTreeMap<String, String>>,
    BTreeMap<String, ReuseEstimate>,
);

fn versions(nodes: &[AssetNode]) -> BTreeMap<String, String> {
    let mut graph = IdentityGraph::default();
    let key = |name: &String| GraphKey {
        kind: "asset".into(),
        name: name.clone(),
    };
    for node in nodes.iter().filter(|n| !n.check) {
        graph.execution_order.push(key(&node.key));
        graph.nodes.insert(
            key(&node.key),
            IdentityNode {
                upstream_keys: node.depends_on.iter().map(key).collect(),
                local_hash: Some(node.definition_hash.clone()),
            },
        );
    }
    expected_graph_identity_hashes(&graph)
        .into_iter()
        .filter_map(|(k, v)| Some((k.name, v?)))
        .collect()
}

pub(crate) async fn preview(
    tx: ControlTransaction,
    (request, job): (&AssetJobRunRequest, &RequestedJob),
    (principal, role): (Uuid, DefaultRole),
) -> Result<(ControlTransaction, Preview), ControlError> {
    let (tx, roles) = person_role_rows(tx, principal, Some(request.target.clone())).await?;
    let visible = |nodes| {
        roles.as_ref().is_some_and(|rows| {
            matches!(
                decide_grant(
                    rows,
                    &PermissionScope {
                        nodes,
                        ..PermissionScope::action(
                            Action::View,
                            Some((request.location_id, &request.target))
                        )
                    },
                    role
                ),
                GrantDecision::Granted(_)
            )
        })
    };
    let (tx, nodes) = asset_nodes(tx, job.snapshot_id).await?;
    if !visible(nodes.iter().map(|n| n.key.clone()).collect()) {
        return Ok((tx, Default::default()));
    }
    let (tx, requested) = if request.reuse {
        (tx, job.selection.clone())
    } else if request.no_job_settings {
        (tx, BTreeSet::new())
    } else if job.kind == crate::runs::models::RunKind::JobGroup {
        use crate::runs::types::RunHost;
        let (tx, defs) =
            crate::scheduler::models::AssetRunHost::definitions(tx, job.snapshot_id).await?;
        let group = defs
            .job_groups
            .get(&request.job_key)
            .ok_or(ControlError::GroupChanged)?;
        let mut requested: BTreeSet<String> = BTreeSet::new();
        for name in group.jobs.keys() {
            let member = defs.jobs.get(name).ok_or(ControlError::GroupChanged)?;
            if member.settings.get("reuse") == Some(&serde_json::Value::Bool(true)) {
                requested.extend(member.selection.iter().cloned());
            }
        }
        (tx, requested)
    } else if job.job.settings.get("reuse") == Some(&serde_json::Value::Bool(true)) {
        (tx, job.selection.clone())
    } else {
        (tx, BTreeSet::new())
    };
    let (mut inputs, mut reuse): Preview = Default::default();
    let mut eligible: BTreeSet<String> = BTreeSet::new();
    for node in nodes
        .iter()
        .filter(|node| job.selection.contains(&node.key))
    {
        inputs.insert(
            node.key.clone(),
            node.depends_on
                .iter()
                .map(|p| {
                    (
                        p.clone(),
                        if job.selection.contains(p) {
                            "selected"
                        } else {
                            "outside"
                        }
                        .to_owned(),
                    )
                })
                .collect(),
        );
        if node.check {
            continue;
        }
        let (outcome, reason) = if !node.cache {
            ("build", "Asset does not allow reuse")
        } else if !requested.contains(&node.key) {
            ("build", "Reuse not requested")
        } else {
            eligible.insert(node.key.clone());
            ("unknown_until_run", "No comparable run in visible history")
        };
        reuse.insert(
            node.key.clone(),
            ReuseEstimate {
                outcome: outcome.into(),
                reason: reason.into(),
                source_run_id: None,
                unknown_until_run: [
                    "actual_reads",
                    "worker_environment",
                    "artifact_availability",
                    "future_outputs",
                ]
                .map(String::from)
                .to_vec(),
            },
        );
    }
    if eligible.is_empty() {
        return Ok((tx, (inputs, reuse)));
    }
    let (tx, may_list) = holds_target_in(
        tx,
        principal,
        (Action::View, request.location_id, &request.target),
        role,
    )
    .await?;
    if !may_list {
        return Ok((tx, (inputs, reuse)));
    }
    let snapshot = request.snapshot.as_deref().unwrap_or(DEFAULT);
    let selected = tx.json_rows("$4", &[("node_key", "TEXT")]);
    let keys: Vec<_> = eligible
        .iter()
        .map(|k| serde_json::json!({"node_key":k}))
        .collect();
    let (mut tx,rows) = query(tx,&format!(
        "WITH history AS (SELECT n.node_key,r.run_id,r.snapshot_id,\
         ROW_NUMBER() OVER (PARTITION BY n.node_key,COALESCE(r.request_json->>'snapshot','default') ORDER BY n.ended_at DESC,r.run_id DESC) AS position,\
         CASE WHEN COALESCE(r.request_json->>'snapshot','default')=$3 THEN 0 ELSE 1 END AS priority \
         FROM {{prefix}}runs r JOIN {{prefix}}run_nodes n ON n.run_id=r.run_id JOIN {selected} ON j.node_key=n.node_key \
         WHERE r.location_id=$1 AND r.target=$2 AND r.kind='job' AND n.kind='node' AND n.status='success' \
         AND n.started_at IS NOT NULL AND n.ended_at IS NOT NULL AND COALESCE(r.request_json->>'snapshot','default') IN ($3,'default')) \
         SELECT node_key,run_id,snapshot_id FROM history WHERE position=1 ORDER BY priority"),
        vec![P::Id(request.location_id),P::Text(request.target.clone()),P::Text(snapshot.into()),P::Json(keys.into())]).await?;
    let current = versions(&nodes);
    let mut previous: BTreeMap<Uuid, BTreeMap<String, String>> = BTreeMap::new();
    previous.insert(job.snapshot_id, current.clone());
    for row in rows {
        let Some(key) = row["node_key"].as_str().filter(|k| eligible.contains(*k)) else {
            continue;
        };
        let Ok(id) = serde_json::from_value::<Uuid>(row["snapshot_id"].clone()) else {
            continue;
        };
        if let std::collections::btree_map::Entry::Vacant(entry) = previous.entry(id) {
            let prior;
            (tx, prior) = asset_nodes(tx, id).await?;
            entry.insert(if visible(prior.iter().map(|n| n.key.clone()).collect()) {
                versions(&prior)
            } else {
                BTreeMap::new()
            });
        }
        let Some(old) = previous[&id].get(key) else {
            continue;
        };
        let Some(estimate) = reuse.get_mut(key) else {
            continue;
        };
        if current.get(key) == Some(old) {
            estimate.outcome = "likely_reuse".into();
            estimate.reason = "Published definitions match".into();
            eligible.remove(key);
        } else if estimate.source_run_id.is_none() {
            estimate.outcome = "likely_rebuild".into();
            estimate.reason = "Asset or upstream definition changed".into();
        } else {
            continue;
        }
        estimate.source_run_id = Some(
            serde_json::from_value(row["run_id"].clone())
                .map_err(|err| ControlError::Schema(err.to_string()))?,
        );
    }
    Ok((tx, (inputs, reuse)))
}
