//! A run on a named snapshot takes its job from the name's newest publication, and moves to a newer one when it starts.

use crate::scheduler::constants::MANIFEST_DOCUMENT;
use std::collections::BTreeSet;

use chrono::{DateTime, Utc};

use uuid::Uuid;

use crate::access::models::Action;
use crate::api::models::DefaultRole;
use crate::declarations::models::JobDefinition;
use crate::runs::models::SkippedVersion;
use crate::runs::types::NewerStart;
use crate::scheduler::_helpers::asset::manual::{
    asset_nodes, job_nodes, narrow, selected_resources,
};
use crate::scheduler::constants::{JOINED_JOB_AUDIT_TAG, PRINCIPAL_ACTOR};
use crate::scheduler::models::{AssetJobRunRequest, AssetRun, JobRunResponse, NamedPublication};
use dagnet_auth::access::main::decisions::decide_with_resolver::decide_with_resolver;
use dagnet_auth::access::main::decisions::person_role_rows::person_role_rows;
use dagnet_auth::access::models::{GrantDecision, PermissionScope};
use dagnet_auth::access::types::GrantResolver;
use dagnet_auth::credentials::main::audit::append_audit::append_audit;
use dagnet_auth::credentials::models::AuditContext;
use dagnet_store::snapshots::constants::DEFAULT;
use dagnet_store::store::errors::ControlError;
use dagnet_store::store::main::{decompress::decompress, query::query};
use dagnet_store::store::models::{ControlTransaction, Parameter};
use dagnet_store::store::types::Row;
use serde_json::json;

/// The job as the newest completed publication of snapshot `name` declares it in its manifest, with that publication's snapshot ID.
pub(crate) async fn named_job(
    transaction: ControlTransaction,
    request: &AssetJobRunRequest,
    name: &str,
) -> Result<
    (
        ControlTransaction,
        Option<(Uuid, JobDefinition<serde_json::Value>)>,
    ),
    ControlError,
> {
    let scope = (request.location_id, request.target.as_str(), name);
    let (transaction, publications) = newer_publications(transaction, scope, (0, 1)).await?;
    let Some(mut publication) = publications.into_iter().next() else {
        return Ok((transaction, None));
    };
    let Some(job) = publication.manifest["jobs"].get_mut(&request.job_key) else {
        return Ok((transaction, None));
    };
    let job: JobDefinition<serde_json::Value> = serde_json::from_value(job.take())
        .map_err(|error| ControlError::Invalid(error.to_string()))?;
    Ok((transaction, Some((publication.snapshot_id, job))))
}

/// The run still waiting on the same named snapshot that `request` asks for again: the same job, narrowed by the same selectors, at the same priority. Ordered resource overrides and job settings must agree too. None for a request on `default`.
pub(crate) async fn waiting_twin(
    transaction: ControlTransaction,
    request: &AssetJobRunRequest,
) -> Result<(ControlTransaction, Option<Uuid>), ControlError> {
    let Some(name) = request.snapshot.as_deref().filter(|name| *name != DEFAULT) else {
        return Ok((transaction, None));
    };
    let (transaction, rows) = query(
        transaction,
        "SELECT request_json, queued_at FROM {prefix}runs WHERE status='queued' AND kind='job' \
         AND cancel_requested_at IS NULL AND worker_instance IS NULL \
         AND location_id=$1 AND target=$2 AND job_key=$3 ORDER BY queued_at, run_id",
        vec![
            Parameter::Id(request.location_id),
            Parameter::Text(request.target.clone()),
            Parameter::Text(request.job_key.clone()),
        ],
    )
    .await?;
    let selectors = |select: &[String], exclude: &[String]| {
        (
            select.iter().cloned().collect::<BTreeSet<String>>(),
            exclude.iter().cloned().collect::<BTreeSet<String>>(),
        )
    };
    let asked = selectors(&request.select, &request.exclude);
    let scope = (request.location_id, request.target.as_str(), name);
    let (transaction, pins) = pinning_publications(transaction, scope).await?;
    let pinned_at = pins.into_iter().map(|(_, completed_at)| completed_at).max();
    for row in rows {
        let run: AssetRun = serde_json::from_value(row["request_json"].clone())
            .map_err(|error| ControlError::Invalid(format!("queued run: {error}")))?;
        let queued_at = time_of(&row, "queued_at")?;
        let held = pinned_at.is_some_and(|pinned_at| pinned_at > queued_at);
        if run.snapshot.as_deref() == Some(name)
            && run.rerun_of_run_id.is_none()
            && selectors(&run.select, &run.exclude) == asked
            && run.priority == request.priority
            && run.resource_overrides == request.resource_overrides
            && run.no_job_settings == request.no_job_settings
            && run.reuse == request.reuse
            && !held
        {
            return Ok((transaction, Some(run.run_id)));
        }
    }
    Ok((transaction, None))
}

/// The request `run`, on a named snapshot, starts with on the newest generation of its name that can still serve it, frozen again from it, with each newer generation it passed over; none for a run on `default`, with nothing newer, or rerunning an earlier run, which keeps that run's snapshot and the nodes it narrowed to.
pub(crate) async fn named_on_newest(
    transaction: ControlTransaction,
    run: &AssetRun,
) -> Result<(ControlTransaction, NewerStart<AssetRun>), ControlError> {
    let Some(name) = run
        .snapshot
        .as_deref()
        .filter(|_| run.rerun_of_run_id.is_none())
    else {
        return Ok((transaction, None));
    };
    let (transaction, rows) = query(
        transaction,
        "SELECT p.generation, r.queued_at FROM {prefix}runs r \
         LEFT JOIN {prefix}publications p ON p.snapshot_id=r.snapshot_id WHERE r.run_id=$1",
        vec![Parameter::Id(run.run_id)],
    )
    .await?;
    let Some(row) = rows.first() else {
        return Ok((transaction, None));
    };
    let own: i64 = row["generation"].as_i64().unwrap_or_default();
    let queued_at = time_of(row, "queued_at")?;
    let scope = (run.location_id, run.target.as_str(), name);
    let (transaction, pins) = pinning_publications(transaction, scope).await?;
    let wall = pins
        .into_iter()
        .filter(|(_, completed_at)| *completed_at > queued_at)
        .map(|(generation, _)| generation)
        .min()
        .unwrap_or(i64::MAX);
    let (mut transaction, mut newer) =
        newer_publications(transaction, scope, (own, i64::MAX)).await?;
    newer.retain(|publication| publication.generation < wall);
    if newer.is_empty() {
        return Ok((transaction, None));
    }
    let mut skipped: Vec<SkippedVersion> = Vec::new();
    for publication in newer {
        let fit;
        (transaction, fit) = refit(transaction, run, &publication).await?;
        match fit {
            Ok(moved) => return Ok((transaction, Some((moved, skipped)))),
            Err((reason_code, message)) => skipped.push(SkippedVersion {
                generation: publication.generation,
                reason_code: reason_code.into(),
                message,
                job_key: run.job_key.clone(),
            }),
        }
    }
    Ok((transaction, Some((run.clone(), skipped))))
}

/// `run` frozen again from `publication`: its job and selectors resolved on it, for a requester who may still run what they resolve to; otherwise why the publication can't serve it.
async fn refit(
    transaction: ControlTransaction,
    run: &AssetRun,
    publication: &NamedPublication,
) -> Result<(ControlTransaction, Result<AssetRun, (&'static str, String)>), ControlError> {
    let Some(job) = publication.manifest["jobs"].get(&run.job_key) else {
        return Ok((
            transaction,
            Err(("member_removed", format!("removes job {}", run.job_key))),
        ));
    };
    let job: JobDefinition<serde_json::Value> = serde_json::from_value(job.clone())
        .map_err(|error| ControlError::Invalid(error.to_string()))?;
    let (transaction, nodes) = asset_nodes(transaction, publication.snapshot_id).await?;
    let (transaction, jobs) = job_nodes(transaction, publication.snapshot_id).await?;
    let selection: BTreeSet<String> = if run.select.is_empty() && run.exclude.is_empty() {
        job.selection.clone()
    } else {
        match narrow(
            (&nodes, &jobs),
            &job.selection,
            (&run.select.join(" "), &run.exclude.join(" ")),
        ) {
            Ok(selection) => selection,
            Err(message) => return Ok((transaction, Err(("selection_removed", message)))),
        }
    };
    if selection.is_empty() {
        return Ok((
            transaction,
            Err(("selection_removed", "selects nothing".into())),
        ));
    }
    let (transaction, allowed) = may_run(transaction, run, &selection, &|selector| {
        super::manual::grant_nodes((&nodes, &jobs), selector)
    })
    .await?;
    if !allowed {
        return Ok((
            transaction,
            Err((
                "access_denied",
                "holds nodes the requester can't run".into(),
            )),
        ));
    }
    let (transaction, resolved) = super::resources::fit(
        transaction,
        run,
        (publication.snapshot_id, &job.settings),
        (&selection, selected_resources(nodes, &selection)),
    )
    .await?;
    let Ok(resolved_resources) = resolved else {
        return Ok((
            transaction,
            Err((
                "resources_unsupported",
                "requires resource placement".into(),
            )),
        ));
    };
    let moved = AssetRun {
        resolved_resources,
        snapshot_id: publication.snapshot_id,
        write_set: selection
            .iter()
            .filter(|key| key.starts_with("asset:"))
            .cloned()
            .collect(),
        selection,
        settings: if run.no_job_settings {
            Default::default()
        } else {
            job.settings
        },
        job_concurrency_limits: job.job_concurrency_limits,
        ..run.clone()
    };
    Ok((transaction, Ok(moved)))
}

/// Whether the person who asked for `run` may still run every node of `selection`; a run nobody asked for always may.
async fn may_run(
    transaction: ControlTransaction,
    run: &AssetRun,
    selection: &BTreeSet<String>,
    resolve: GrantResolver<'_>,
) -> Result<(ControlTransaction, bool), ControlError> {
    let Some(id) = run
        .requested_by
        .as_deref()
        .and_then(|actor| actor.strip_prefix(PRINCIPAL_ACTOR))
    else {
        return Ok((transaction, true));
    };
    let principal = Uuid::parse_str(id)
        .map_err(|error| ControlError::Invalid(format!("requester {id}: {error}")))?;
    let (transaction, rows) =
        person_role_rows(transaction, principal, Some(run.target.clone())).await?;
    let Some(rows) = rows else {
        return Ok((transaction, false));
    };
    let scope = PermissionScope {
        nodes: selection.clone(),
        ..PermissionScope::action(Action::JobRun, Some((run.location_id, &run.target)))
    };
    let granted = matches!(
        decide_with_resolver(&rows, &scope, DefaultRole::None, Some(resolve)),
        GrantDecision::Granted(_)
    );
    Ok((transaction, granted))
}

/// The generation of its name that snapshot `snapshot_id` was published as; none before its publication completes.
pub(crate) async fn generation_of(
    transaction: ControlTransaction,
    snapshot_id: Uuid,
) -> Result<(ControlTransaction, Option<i64>), ControlError> {
    let (transaction, rows) = query(
        transaction,
        "SELECT generation FROM {prefix}publications WHERE snapshot_id=$1",
        vec![Parameter::Id(snapshot_id)],
    )
    .await?;
    Ok((
        transaction,
        rows.first().and_then(|row| row["generation"].as_i64()),
    ))
}

/// The generation and completion time of each completed publication of snapshot `name` that keeps the runs already waiting on it where they are (`dgn publish --pin-queued`).
async fn pinning_publications(
    transaction: ControlTransaction,
    (location_id, target, name): (Uuid, &str, &str),
) -> Result<(ControlTransaction, Vec<(i64, DateTime<Utc>)>), ControlError> {
    let (transaction, rows) = query(
        transaction,
        "SELECT generation, completed_at, source FROM {prefix}publications \
         WHERE location_id=$1 AND target=$2 AND name=$3 AND retired_at IS NULL AND generation IS NOT NULL",
        vec![
            Parameter::Id(location_id),
            Parameter::Text(target.to_owned()),
            Parameter::Text(name.to_owned()),
        ],
    )
    .await?;
    let mut pins: Vec<(i64, DateTime<Utc>)> = Vec::new();
    for row in rows
        .iter()
        .filter(|row| row["source"]["pin_queued"] == true)
    {
        pins.push((
            row["generation"].as_i64().unwrap_or_default(),
            time_of(row, "completed_at")?,
        ));
    }
    Ok((transaction, pins))
}

/// The time in column `column` of `row`.
fn time_of(row: &Row, column: &str) -> Result<DateTime<Utc>, ControlError> {
    serde_json::from_value(row[column].clone())
        .map_err(|error| ControlError::Invalid(format!("{column}: {error}")))
}

/// The completed publications of snapshot `name` after generation `after`, newest first and at most `limit`, each with its manifest.
async fn newer_publications(
    transaction: ControlTransaction,
    (location_id, target, name): (Uuid, &str, &str),
    (after, limit): (i64, i64),
) -> Result<(ControlTransaction, Vec<NamedPublication>), ControlError> {
    let body = transaction.hex_column("b.body");
    let (transaction, rows) = query(
        transaction,
        &format!(
            "SELECT p.snapshot_id, p.generation, {body} AS body FROM {{prefix}}publications p \
             JOIN {{prefix}}snapshot_documents d ON d.snapshot_id=p.snapshot_id AND d.kind='{MANIFEST_DOCUMENT}' \
             JOIN {{prefix}}documents b ON b.document_hash=d.document_hash \
             WHERE p.location_id=$1 AND p.target=$2 AND p.name=$3 AND p.retired_at IS NULL AND p.generation>$4 \
             ORDER BY p.generation DESC LIMIT $5"
        ),
        vec![
            Parameter::Id(location_id),
            Parameter::Text(target.to_owned()),
            Parameter::Text(name.to_owned()),
            Parameter::Integer(after),
            Parameter::Integer(limit),
        ],
    )
    .await?;
    let invalid = |error: serde_json::Error| ControlError::Invalid(error.to_string());
    let mut publications: Vec<NamedPublication> = Vec::new();
    for row in rows {
        let snapshot_id: Uuid =
            serde_json::from_value(row["snapshot_id"].clone()).map_err(invalid)?;
        let manifest: serde_json::Value = serde_json::from_slice(&decompress(&row["body"])?)
            .map_err(|error| {
                ControlError::Schema(format!(
                    "stored manifest of snapshot {snapshot_id}: {error}"
                ))
            })?;
        publications.push(NamedPublication {
            snapshot_id,
            generation: row["generation"].as_i64().unwrap_or_default(),
            manifest,
        });
    }
    Ok((transaction, publications))
}

/// Record that `request` joined the waiting run `run_id` instead of queuing its own.
pub(crate) async fn join_waiting(
    transaction: ControlTransaction,
    context: &AuditContext,
    (request, run_id): (&AssetJobRunRequest, Uuid),
) -> Result<(ControlTransaction, JobRunResponse), ControlError> {
    let transaction = append_audit(
        transaction,
        context,
        (
            Uuid::new_v5(&request.run_id, JOINED_JOB_AUDIT_TAG),
            "job.run_joined",
        ),
        (
            json!({"location_id":request.location_id,"target":request.target,"job_key":request.job_key,"run_id":run_id}),
            json!(null),
            json!({"request":request}),
        ),
    )
    .await?;
    Ok((
        transaction,
        JobRunResponse {
            applied: false,
            run_id,
        },
    ))
}
