//! Read, refuse and narrow the published job a person asks `dgn server` to run.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

use uuid::Uuid;

use crate::access::main::authorize_listing::authorize_listing;
use crate::access::models::Action;
use crate::api::models::DefaultRole;
use crate::declarations::models::JobDefinition;
use crate::runs::main::history::record_authored::record_authored;
use crate::runs::models::RunKind;
use crate::runs::types::RunHost;
use crate::scheduler::constants::{CHECK_KIND, MANUAL_JOB_AUDIT_TAG};
use crate::scheduler::models::{
    AssetJobRunRequest, AssetNode, AssetRun, AssetRunHost, RequestedJob,
};
use dagnet_auth::access::main::decisions::authorize_person::authorize_person;
use dagnet_auth::access::main::decisions::authorize_with_resolver::authorize_with_resolver;
use dagnet_auth::access::models::PermissionScope;
use dagnet_auth::credentials::main::audit::append_audit::append_audit;
use dagnet_auth::credentials::models::AuditContext;
use dagnet_control::inventory::main::{capacity::capacity, unplaceable::unplaceable};
use dagnet_control::inventory::models::Reading;
use dagnet_planner::plan::models::JobNodes;
use dagnet_store::snapshots::{constants::DEFAULT, models::Target};
use dagnet_store::store::errors::ControlError;
use dagnet_store::store::main::{decompress::decompress, query::query};
use dagnet_store::store::models::{ControlTransaction, Parameter};
use dagnet_store::store::types::Row;
use serde_json::json;

/// The job `request` names, from its snapshot's newest generation, with that generation's snapshot ID and the nodes the run builds; none when no such job is published.
async fn requested_job(
    transaction: ControlTransaction,
    request: &AssetJobRunRequest,
    (context, principal, default_role): (&AuditContext, Uuid, DefaultRole),
) -> Result<(ControlTransaction, (AuditContext, RequestedJob)), ControlError> {
    let named = request
        .snapshot
        .as_deref()
        .filter(|name| *name != dagnet_store::snapshots::constants::DEFAULT);
    let (transaction, published) = match named {
        Some(name) => {
            let (transaction, job) =
                crate::scheduler::_helpers::asset::named::named_job(transaction, request, name)
                    .await?;
            (transaction, job.map(|(id, job)| (id, job, RunKind::Job)))
        }
        None => current_job(transaction, request).await?,
    };
    let Some((snapshot_id, job, kind)) = published else {
        return refuse_unknown_job(transaction, (context, principal), (request, default_role))
            .await;
    };
    let (transaction, nodes) = asset_nodes(transaction, snapshot_id).await?;
    let narrowed = !request.select.is_empty() || !request.exclude.is_empty();
    let (transaction, jobs) = if narrowed || named.is_some() {
        job_nodes(transaction, snapshot_id).await?
    } else {
        (transaction, JobNodes::default())
    };
    let selection = if narrowed {
        narrow(
            (&nodes, &jobs),
            &job.selection,
            (&request.select.join(" "), &request.exclude.join(" ")),
        )
        .map_err(ControlError::Invalid)?
    } else {
        job.selection.clone()
    };
    let resolve = |selector: &str| grant_nodes((&nodes, &jobs), selector);
    let (transaction, context) = authorize_with_resolver(
        transaction,
        (context, principal),
        (
            &PermissionScope {
                nodes: selection.clone(),
                ..PermissionScope::action(
                    Action::JobRun,
                    Some((request.location_id, &request.target)),
                )
            },
            if named.is_some() {
                Some(&resolve)
            } else {
                None
            },
        ),
        default_role,
    )
    .await?;
    let resources = selected_resources(nodes, &selection);
    Ok((
        transaction,
        (
            context,
            RequestedJob {
                snapshot_id,
                kind,
                job,
                selection,
                resources,
                changes: Default::default(),
            },
        ),
    ))
}

/// A default role's selector may match nothing on this generation. Never fall back to default's nodes.
pub(super) fn grant_nodes(graph: (&[AssetNode], &JobNodes), selector: &str) -> Vec<String> {
    if selector.trim().is_empty() {
        return Vec::new();
    }
    selected_nodes(graph, (selector, ""))
        .unwrap_or_default()
        .into_iter()
        .map(|node| node.key.clone())
        .collect()
}

/// The job or group as the target's current snapshot publishes it, with that snapshot's ID.
async fn current_job(
    transaction: ControlTransaction,
    request: &AssetJobRunRequest,
) -> Result<
    (
        ControlTransaction,
        Option<(Uuid, JobDefinition<serde_json::Value>, RunKind)>,
    ),
    ControlError,
> {
    let (transaction, rows) = query(transaction,
        "SELECT j.snapshot_id, j.definition_json, j.kind FROM {prefix}jobs j JOIN {prefix}current_snapshots c ON c.location_id=j.location_id \
         AND c.target=j.target AND c.snapshot_id=j.snapshot_id WHERE j.location_id=$1 AND j.target=$2 AND j.job_key=$3 AND j.kind IN ('job','group')",
        vec![Parameter::Id(request.location_id), Parameter::Text(request.target.clone()), Parameter::Text(request.job_key.clone())]).await?;
    let invalid = |error: serde_json::Error| ControlError::Invalid(error.to_string());
    let job = rows
        .into_iter()
        .next()
        .map(|row| {
            Ok::<_, ControlError>((
                serde_json::from_value(row["snapshot_id"].clone()).map_err(invalid)?,
                serde_json::from_value(row["definition_json"].clone()).map_err(invalid)?,
                serde_json::from_value(row["kind"].clone()).map_err(invalid)?,
            ))
        })
        .transpose()?;
    Ok((transaction, job))
}

/// An unknown job is refused like a forbidden one unless the person may run every node of the target.
pub(crate) async fn refuse_unknown_job<T>(
    transaction: ControlTransaction,
    (context, principal): (&AuditContext, Uuid),
    (request, default_role): (&AssetJobRunRequest, DefaultRole),
) -> Result<(ControlTransaction, T), ControlError> {
    let (transaction, rows) = query(transaction,
        "SELECT n.node_key FROM {prefix}snapshot_nodes n JOIN {prefix}current_snapshots c ON c.snapshot_id=n.snapshot_id \
         WHERE c.location_id=$1 AND c.target=$2",
        vec![Parameter::Id(request.location_id), Parameter::Text(request.target.clone())]).await?;
    let nodes: BTreeSet<String> = rows
        .iter()
        .filter_map(|row| row["node_key"].as_str().map(str::to_owned))
        .collect();
    authorize_person(
        transaction,
        (context, principal),
        &PermissionScope {
            nodes,
            ..PermissionScope::action(Action::JobRun, Some((request.location_id, &request.target)))
        },
        default_role,
    )
    .await?;
    Err(ControlError::Invalid(format!(
        "no job {} is published as snapshot {} in this location and target",
        request.job_key,
        request
            .snapshot
            .as_deref()
            .unwrap_or(dagnet_store::snapshots::constants::DEFAULT)
    )))
}

/// A run process stays on one host, but each member of a group has its own process.
pub(crate) async fn job_conflicts(
    transaction: ControlTransaction,
    (snapshot, kind, name): (Uuid, RunKind, &str),
    resources: &BTreeMap<String, serde_json::Value>,
    readings: &[Reading],
) -> Result<(ControlTransaction, BTreeMap<String, String>), ControlError> {
    let mut conflicts: BTreeMap<String, String> = BTreeMap::new();
    if resources.len() <= 1 {
        return Ok((transaction, conflicts));
    }
    let mut check = |job: &str, requests: &BTreeMap<String, serde_json::Value>| {
        if requests.len() <= 1
            || readings
                .chunk_by(|a, b| a.host_id == b.host_id)
                .any(|host| unplaceable(requests, host).is_empty())
            || !unplaceable(requests, readings).is_empty()
        {
            return;
        }
        let needs = requests
            .iter()
            .map(|(key, request)| format!("{key} needs {request}"))
            .collect::<Vec<_>>()
            .join("; ");
        conflicts.insert(format!("job:{job}"), format!("Job {job}: {needs}. No single host has these resources together. Split the nodes into member jobs of a group."));
    };
    if kind != RunKind::JobGroup {
        check(name, resources);
        return Ok((transaction, conflicts));
    }
    let (transaction, definitions) = AssetRunHost::definitions(transaction, snapshot).await?;
    let group = definitions
        .job_groups
        .get(name)
        .ok_or_else(|| ControlError::Invalid("Missing group definition".into()))?;
    for member in group.jobs.keys() {
        let job = definitions
            .jobs
            .get(member)
            .ok_or_else(|| ControlError::Invalid("Missing group member".into()))?;
        check(
            member,
            &resources
                .iter()
                .filter(|(key, _)| job.selection.contains(*key))
                .map(|(key, request)| (key.clone(), request.clone()))
                .collect(),
        );
    }
    Ok((transaction, conflicts))
}

/// Reject impossible device requests before enqueue. Temporary contention waits at admission.
pub(crate) async fn unsupported(
    tx: ControlTransaction,
    scope: (Uuid, &str),
    job: (Uuid, RunKind, &str),
    (mut resources, strict): (BTreeMap<String, serde_json::Value>, bool),
) -> Result<(ControlTransaction, Option<String>), ControlError> {
    if resources.is_empty() {
        return Ok((tx, None));
    }
    let (tx, readings) = capacity(tx, scope).await?;
    let (tx, conflicts) = job_conflicts(tx, job, &resources, &readings).await?;
    if let Some(reason) = conflicts.into_values().next() {
        return Ok((tx, Some(reason)));
    }
    resources.retain(|_, request| {
        strict || request.get("gpu").is_some() || request.get("extra").is_some()
    });
    Ok((tx, unplaceable(&resources, &readings).into_iter().next().map(|key| format!("{key} requests resources that no available worker can provide. Check sandbox worker capacity or exclude the node."))))
}

/// Only a selected asset can require placement or disclose its request in Plan.
pub(crate) fn selected_resources(
    nodes: Vec<AssetNode>,
    selection: &BTreeSet<String>,
) -> BTreeMap<String, serde_json::Value> {
    nodes
        .into_iter()
        .filter(|node| selection.contains(&node.key))
        .filter_map(|node| Some((node.key, node.resources?)))
        .collect()
}

/// The nodes of `job_selection` that `select` (or everything) less `exclude` keeps, as `dgn build` resolves them over `nodes`; refused when that leaves nothing. A node whose upstream asset is left out reads that asset's latest result when it runs.
pub(crate) fn narrow(
    (nodes, jobs): (&[AssetNode], &JobNodes),
    job_selection: &BTreeSet<String>,
    (select, exclude): (&str, &str),
) -> Result<BTreeSet<String>, String> {
    let kept: Vec<&AssetNode> = selected_nodes((nodes, jobs), (select, exclude))?
        .into_iter()
        .filter(|node| job_selection.contains(&node.key))
        .collect();
    let selection: BTreeSet<String> = kept.iter().map(|node| node.key.clone()).collect();
    if selection.is_empty() {
        return Err("the selectors leave nothing of the job to run".into());
    }
    Ok(selection)
}

/// The assets and checks of `nodes` that `select` (or everything) less `exclude` picks, in build order, as `dgn build` resolves them, with `job:<name>` resolved over `jobs`.
pub(crate) fn selected_nodes<'a>(
    (nodes, jobs): (&'a [AssetNode], &JobNodes),
    (select, exclude): (&str, &str),
) -> Result<Vec<&'a AssetNode>, String> {
    let keys: HashMap<String, &AssetNode> = nodes
        .iter()
        .map(|node| (bare_name(&node.key), node))
        .collect();
    let order = dagnet_planner::plan::main::asset_order::asset_order(
        nodes
            .iter()
            .map(|node| (bare_name(&node.key), parent_names(node)))
            .collect(),
        nodes
            .iter()
            .map(|node| (bare_name(&node.key), node.tags.clone()))
            .collect(),
        (
            nodes
                .iter()
                .filter(|node| node.check)
                .map(|node| bare_name(&node.key))
                .collect(),
            jobs,
        ),
        (select, exclude, false),
    )?;
    Ok(order
        .iter()
        .filter_map(|name| keys.get(name).copied())
        .collect())
}

/// The nodes each job and job group of one snapshot builds, by bare name, from the definitions it published, so a named snapshot's jobs resolve too.
pub(crate) async fn job_nodes(
    transaction: ControlTransaction,
    snapshot_id: Uuid,
) -> Result<(ControlTransaction, JobNodes), ControlError> {
    let (transaction, definitions) =
        <AssetRunHost as RunHost>::definitions(transaction, snapshot_id).await?;
    let names = |selection: &BTreeSet<String>| -> HashSet<String> {
        selection.iter().map(|key| bare_name(key)).collect()
    };
    let jobs = JobNodes {
        jobs: definitions
            .jobs
            .iter()
            .map(|(name, job)| (name.clone(), names(&job.selection)))
            .collect(),
        job_groups: definitions
            .job_groups
            .iter()
            .map(|(name, group)| (name.clone(), names(&group.job.selection)))
            .collect(),
    };
    Ok((transaction, jobs))
}

/// Every asset and check of one snapshot, with its upstream keys and tags.
pub(crate) async fn asset_nodes(
    transaction: ControlTransaction,
    snapshot_id: Uuid,
) -> Result<(ControlTransaction, Vec<AssetNode>), ControlError> {
    let (transaction, rows) = asset_node_rows(transaction, snapshot_id).await?;
    Ok((transaction, decode_asset_nodes(rows)?))
}

/// Every asset and check row of one snapshot, its body still compressed, so a caller can decode it after the transaction ends.
pub(crate) async fn asset_node_rows(
    transaction: ControlTransaction,
    snapshot_id: Uuid,
) -> Result<(ControlTransaction, Vec<Row>), ControlError> {
    let body = transaction.hex_column("d.body");
    query(
        transaction,
        &format!(
            "SELECT n.node_key, n.node_kind, n.node_hash, {body} AS body FROM {{prefix}}snapshot_nodes n \
             JOIN {{prefix}}node_definitions d ON d.node_hash=n.node_hash \
             WHERE n.snapshot_id=$1 AND n.node_kind IN ('asset','check')"
        ),
        vec![Parameter::Id(snapshot_id)],
    )
    .await
}

/// The assets and checks in rows [`asset_node_rows`] read, with their upstream keys and tags.
pub(crate) fn decode_asset_nodes(rows: Vec<Row>) -> Result<Vec<AssetNode>, ControlError> {
    let mut nodes: Vec<AssetNode> = Vec::new();
    for row in rows {
        let key = row["node_key"].as_str().unwrap_or_default().to_owned();
        let node: serde_json::Value = serde_json::from_slice(&decompress(&row["body"])?)
            .map_err(|error| ControlError::Schema(format!("stored node {key}: {error}")))?;
        let strings = |field: &str| -> Vec<String> {
            node["definition"][field]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(serde_json::Value::as_str)
                .map(str::to_owned)
                .collect()
        };
        let definition = &node["definition"];
        let text = |field: &str| definition[field].as_str().map(str::to_owned);
        nodes.push(AssetNode {
            check: row["node_kind"] == CHECK_KIND,
            cache: definition["cache"].as_bool().unwrap_or(false),
            runtime_producer: text("runtime_producer"),
            resources: definition.get("resources").cloned(),
            depends_on: strings("depends_on"),
            tags: strings("tags"),
            path: text("path"),
            description: text("description"),
            columns: serde_json::from_value(definition["columns"].clone()).unwrap_or_default(),
            column_lineage: serde_json::from_value(definition["column_lineage"].clone())
                .unwrap_or_default(),
            definition_hash: row["node_hash"].as_str().unwrap_or_default().to_owned(),
            severity: text("severity"),
            key,
        });
    }
    Ok(nodes)
}

/// The bare names of the nodes `node` reads.
fn parent_names(node: &AssetNode) -> Vec<String> {
    node.depends_on.iter().map(|key| bare_name(key)).collect()
}

/// A node key without its kind, as selectors name it.
pub(crate) fn bare_name(key: &str) -> String {
    key.split_once(':').map_or(key, |(_, name)| name).to_owned()
}

/// Queue `request` as its own run of `job` on `snapshot_id`, building `selection`, and record who asked for it.
pub(crate) async fn queue_own(
    transaction: ControlTransaction,
    context: &AuditContext,
    (request, requested): (&AssetJobRunRequest, RequestedJob),
    authored: &serde_json::Value,
) -> Result<ControlTransaction, ControlError> {
    let RequestedJob {
        snapshot_id,
        kind,
        job,
        selection,
        ..
    } = requested;
    let run = AssetRun {
        run_id: request.run_id,
        resource_overrides: request.resource_overrides.clone(),
        no_job_settings: request.no_job_settings,
        reuse: request.reuse,
        resolved_resources: requested.resources,
        location_id: request.location_id,
        target: request.target.clone(),
        snapshot_id,
        job_key: request.job_key.clone(),
        trigger_id: None,
        tick_id: None,
        requested_by: Some(context.actor.clone()),
        priority: request.priority,
        snapshot: request.snapshot.clone().filter(|name| name != DEFAULT),
        select: request.select.clone(),
        exclude: request.exclude.clone(),
        write_set: selection
            .iter()
            .filter(|key| kind == RunKind::Job && key.starts_with("asset:"))
            .cloned()
            .collect(),
        selection,
        settings: job.settings,
        job_concurrency_limits: job.job_concurrency_limits,
        rerun_of_run_id: None,
        chain_run_id: None,
        kind,
        parent_run_id: None,
        member_attempt: None,
        retry: None,
    };
    let transaction = run.enqueue_checked(transaction).await?;
    let transaction = record_authored(transaction, context, (request.run_id, authored)).await?;
    let transaction = append_audit(
        transaction,
        context,
        (
            Uuid::new_v5(&request.run_id, MANUAL_JOB_AUDIT_TAG),
            "job.run_requested",
        ),
        (
            json!({"location_id":request.location_id,"target":request.target,"job_key":request.job_key,"run_id":request.run_id}),
            json!(null),
            json!({"request":request,"selection":run.selection}),
        ),
    )
    .await?;
    Ok(transaction)
}

/// Refuse `request` before reading anything: a named snapshot on a target that has them switched off, or a missing target, job or reason.
pub(crate) fn validate_launch(
    request: &AssetJobRunRequest,
    allow_named_snapshots: bool,
) -> Result<(), ControlError> {
    if let Some(name) = &request.snapshot {
        Target {
            location_id: request.location_id,
            target: request.target.clone(),
            allow_named_snapshots,
        }
        .key(name)?;
    }
    if request.target.trim().is_empty()
        || request.job_key.trim().is_empty()
        || request.reason.trim().is_empty()
    {
        return Err(ControlError::Invalid(
            "a job run needs a target, job and reason".into(),
        ));
    }
    Ok(())
}

/// The person may run jobs on the request's target, and may list its nodes when they narrow the job.
pub(crate) async fn authorize_launch(
    transaction: ControlTransaction,
    (context, principal): (&AuditContext, Uuid),
    (request, default_role): (&AssetJobRunRequest, DefaultRole),
) -> Result<(ControlTransaction, AuditContext), ControlError> {
    let target = (request.location_id, request.target.as_str());
    let (transaction, context) = authorize_person(
        transaction,
        (context, principal),
        &PermissionScope::action(Action::JobRun, Some(target)),
        default_role,
    )
    .await?;
    if request.select.is_empty()
        && request.exclude.is_empty()
        && !request.resource_overrides.iter().any(|v| v.contains('@'))
    {
        return Ok((transaction, context));
    }
    let (transaction, _) =
        authorize_listing::<Action>(transaction, (&context, principal), target, default_role)
            .await?;
    Ok((transaction, context))
}

/// The job `request` names and the nodes its run builds, which the person must be allowed to run; an unknown job is refused like a forbidden one.
pub(crate) async fn authorized_job(
    transaction: ControlTransaction,
    (context, principal): (&AuditContext, Uuid),
    (request, default_role): (&AssetJobRunRequest, DefaultRole),
) -> Result<(ControlTransaction, (AuditContext, RequestedJob)), ControlError> {
    let (transaction, (context, mut job)) =
        requested_job(transaction, request, (context, principal, default_role)).await?;
    if request.no_job_settings {
        job.job.settings.clear();
    }
    let (transaction, changes) = super::resources::resolve(
        transaction,
        (job.snapshot_id, job.kind, &request.job_key),
        (&job.selection, &job.job.settings),
        (&request.resource_overrides, request.no_job_settings),
    )
    .await?;
    job.changes = changes.map_err(ControlError::Invalid)?;
    job.resources = super::resources::apply(job.resources, &job.changes);
    Ok((transaction, (context, job)))
}
