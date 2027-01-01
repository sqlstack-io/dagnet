//! Resolve only authorized selections, using the same snapshot for selectors and profiles.
use crate::runs::{models::RunKind, types::RunHost};
use crate::scheduler::_helpers::asset::manual::{asset_nodes, job_nodes, selected_nodes};
use crate::scheduler::{constants::MANIFEST_DOCUMENT, models::AssetRunHost};
use crate::snapshots::main::read_snapshot_documents::read_snapshot_documents;
use dagnet_control::inventory::main::resolve_resource_overrides::resolve_resource_overrides;
use dagnet_store::store::{errors::ControlError, models::ControlTransaction};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
use uuid::Uuid;

pub(crate) fn subset(
    requests: &BTreeMap<String, Value>,
    selection: &BTreeSet<String>,
) -> BTreeMap<String, Value> {
    selection
        .iter()
        .filter_map(|key| Some((key.clone(), requests.get(key)?.clone())))
        .collect()
}

/// Resolve on the full job or group before narrowing to a retry's unfinished nodes.
pub(crate) async fn fit(
    tx: ControlTransaction,
    run: &crate::scheduler::models::AssetRun,
    (snapshot, settings): (Uuid, &BTreeMap<String, Value>),
    (selection, requests): (&BTreeSet<String>, BTreeMap<String, Value>),
) -> Result<(ControlTransaction, Result<BTreeMap<String, Value>, String>), ControlError> {
    let job = (snapshot, run.kind, run.job_key.as_str());
    let (tx, changes) = resolve(
        tx,
        job,
        (selection, settings),
        (&run.resource_overrides, run.no_job_settings),
    )
    .await?;
    let changes = match changes {
        Ok(changes) => changes,
        Err(reason) => return Ok((tx, Err(reason))),
    };
    let requests = apply(requests, &changes);
    let (tx, missing) = super::manual::unsupported(
        tx,
        (run.location_id, &run.target),
        job,
        (requests.clone(), !changes.is_empty()),
    )
    .await?;
    Ok((
        tx,
        match missing {
            Some(reason) => Err(reason),
            None => Ok(requests),
        },
    ))
}

pub(crate) async fn resolve(
    tx: ControlTransaction,
    (snapshot, kind, name): (Uuid, RunKind, &str),
    (selection, settings): (&BTreeSet<String>, &BTreeMap<String, Value>),
    (flags, suppress): (&[String], bool),
) -> Result<(ControlTransaction, Result<BTreeMap<String, Value>, String>), ControlError> {
    let mut values: Vec<(&str, Option<&BTreeSet<String>>)> = Vec::new();
    let definitions;
    let mut tx = tx;
    if !suppress {
        if kind == RunKind::JobGroup {
            (tx, definitions) = AssetRunHost::definitions(tx, snapshot).await?;
            let group = definitions
                .job_groups
                .get(name)
                .ok_or(ControlError::GroupChanged)?;
            for member in group.jobs.keys() {
                let job = definitions
                    .jobs
                    .get(member)
                    .ok_or(ControlError::GroupChanged)?;
                if !job.selection.is_disjoint(selection) {
                    values.extend(
                        overrides(&job.settings)?
                            .into_iter()
                            .map(|v| (v, Some(&job.selection))),
                    );
                }
            }
        }
        values.extend(overrides(settings)?.into_iter().map(|v| (v, None)));
    }
    values.extend(flags.iter().map(|v| (v.as_str(), None)));
    if values.is_empty() {
        return Ok((tx, Ok(BTreeMap::new())));
    }
    let (tx, nodes) = asset_nodes(tx, snapshot).await?;
    let (tx, jobs) = job_nodes(tx, snapshot).await?;
    let (tx, mut documents) =
        read_snapshot_documents(tx, snapshot, Some(&[MANIFEST_DOCUMENT])).await?;
    let profiles = documents
        .remove(MANIFEST_DOCUMENT)
        .and_then(|mut graph| graph.get_mut("resource_profiles").map(Value::take))
        .map(serde_json::from_value)
        .transpose()
        .map_err(|e| ControlError::Invalid(e.to_string()))?
        .unwrap_or_default();
    let assets: BTreeMap<String, Value> = nodes
        .iter()
        .filter(|n| !n.check && selection.contains(&n.key))
        .map(|n| (n.key.clone(), n.resources.clone().unwrap_or_default()))
        .collect();
    let changes = resolve_resource_overrides(assets, &profiles, values, |selector| {
        let canonical = dagnet_planner::plan::main::canonical_jobs::canonical_jobs(
            selector,
            |key| jobs.jobs.contains_key(key),
            |key| jobs.job_groups.contains_key(key),
        );
        Ok(selected_nodes((&nodes, &jobs), (&canonical, ""))?
            .into_iter()
            .map(|n| n.key.clone())
            .collect())
    });
    Ok((tx, changes))
}

fn overrides(settings: &BTreeMap<String, Value>) -> Result<Vec<&str>, ControlError> {
    let Some(values) = settings.get("resources") else {
        return Ok(Vec::new());
    };
    let invalid = || ControlError::Invalid("settings.resources must be a list of strings".into());
    values
        .as_array()
        .ok_or_else(invalid)?
        .iter()
        .map(|v| v.as_str().ok_or_else(invalid))
        .collect()
}

pub(crate) fn apply(
    mut requests: BTreeMap<String, Value>,
    changes: &BTreeMap<String, Value>,
) -> BTreeMap<String, Value> {
    for (key, change) in changes {
        if let Some(request) = requests.get_mut(key) {
            request.clone_from(&change["after"]);
        }
    }
    requests
}
