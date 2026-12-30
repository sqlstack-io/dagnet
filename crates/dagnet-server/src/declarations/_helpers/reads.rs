//! Job and trigger reads inside a caller's transaction, so authorization and results share one view.

use uuid::Uuid;

use crate::declarations::_helpers::job_detail::{
    Caps, DeclaredJobConcurrencyLimits, ignores_audit_failures, job_concurrency_limit_uses,
    run_concurrency,
};
use crate::declarations::constants::UPCOMING_TIMES;
use crate::declarations::models::{
    AssetDeclarations, JobConcurrencyLimitUse, JobRecord, ProviderRecord, StoredJob,
};
use crate::declarations::types::PublishedReadHost;
use chrono::{DateTime, Utc};
use dagnet_control::scheduler::main::next_schedule_time::next_schedule_time;
use dagnet_control::scheduler::models::{Schedule, TickRecord};
use dagnet_store::store::errors::ControlError;
use dagnet_store::store::main::query_records::query_records;
use dagnet_store::store::models::{ControlTransaction, Parameter};

/// The target's current jobs and groups, each job concurrency limit against this server's `caps`.
pub(crate) async fn jobs_in<H: PublishedReadHost>(
    transaction: ControlTransaction,
    (location_id, target): (Uuid, &str),
    caps: &Caps,
) -> Result<(ControlTransaction, Vec<JobRecord<H::ShownWork>>), ControlError> {
    let (transaction, stored): (_, Vec<StoredJob<H::Work>>) = query_records(
        transaction,
        "SELECT job_key, kind, snapshot_id, definition_json FROM {prefix}jobs \
         WHERE location_id=$1 AND target=$2 ORDER BY job_key",
        vec![Parameter::Id(location_id), Parameter::Text(target.into())],
    )
    .await?;
    let declared: Vec<DeclaredJobConcurrencyLimits<'_>> = stored
        .iter()
        .map(|job| {
            (
                job.job_key.as_str(),
                &job.definition_json.job_concurrency_limits,
            )
        })
        .collect();
    let job_concurrency_limits: Vec<Vec<JobConcurrencyLimitUse>> = stored
        .iter()
        .map(|job| {
            job_concurrency_limit_uses((&job.job_key, &job.definition_json), &declared, caps)
        })
        .collect();
    let jobs: Vec<JobRecord<H::ShownWork>> = stored
        .into_iter()
        .zip(job_concurrency_limits)
        .map(|(job, job_concurrency_limits)| JobRecord {
            concurrency: run_concurrency(&job.definition_json),
            ignore_audit_failures: ignores_audit_failures(&job.definition_json),
            work: H::shown_work(&job.definition_json.work),
            resolved_concurrency: job.definition_json.resolved_concurrency,
            job_key: job.job_key,
            kind: job.kind,
            description: job.definition_json.description,
            selection: job.definition_json.selection,
            job_concurrency_limits,
            snapshot_id: job.snapshot_id,
            select: job.definition_json.select,
            declared_at: job.definition_json.declared_at,
            owner: job.definition_json.owner,
            overlap: job.definition_json.overlap,
            on_failure: job.definition_json.on_failure,
        })
        .collect();
    Ok((transaction, jobs))
}

pub(crate) fn snapshot_manifest(
    document: Option<&serde_json::Value>,
) -> Result<AssetDeclarations, ControlError> {
    use serde::Deserialize;
    AssetDeclarations::deserialize(document.unwrap_or(&serde_json::Value::Null))
        .map_err(|error| ControlError::Schema(error.to_string()))
}

/// Resolve provider usage against jobs from the same publication as the document.
pub(crate) fn snapshot_providers<'a>(
    document: Option<&serde_json::Value>,
    jobs: impl Iterator<Item = (&'a String, &'a std::collections::BTreeSet<String>)> + Clone,
) -> Result<Vec<ProviderRecord>, ControlError> {
    use serde::Deserialize;
    let Some(document) = document else {
        return Ok(Vec::new());
    };
    let mut providers = Vec::<ProviderRecord>::deserialize(&document["providers"])
        .map_err(|error| ControlError::Invalid(format!("providers document: {error}")))?;
    for provider in &mut providers {
        provider.jobs.clear();
        provider.job_nodes.clear();
        for (key, selected) in jobs.clone() {
            let matched: Vec<String> = provider
                .nodes
                .iter()
                .filter(|key| selected.contains(*key))
                .cloned()
                .collect();
            if !matched.is_empty() {
                provider.jobs.push(key.clone());
                provider.job_nodes.insert(key.clone(), matched);
            }
        }
    }
    Ok(providers)
}

/// The newest tick of every published trigger in the target, each found through the trigger-time index.
pub(crate) async fn latest_ticks_in(
    transaction: ControlTransaction,
    (location_id, target): (Uuid, &str),
) -> Result<(ControlTransaction, Vec<TickRecord>), ControlError> {
    query_records(transaction,
        "SELECT k.tick_id, k.trigger_id, k.scheduled_for, k.evaluated_at, k.epoch, k.outcome, k.run_id, k.covered_by_run_id, k.active_run_id, \
         k.missed_count, k.first_missed_at, k.last_missed_at \
         FROM {prefix}triggers t JOIN {prefix}ticks k ON k.tick_id=(SELECT x.tick_id FROM {prefix}ticks x WHERE x.trigger_id=t.trigger_id \
         ORDER BY x.scheduled_for DESC LIMIT 1) \
         WHERE t.location_id=$1 AND t.target=$2 AND t.removed_in_snapshot_id IS NULL",
        vec![Parameter::Id(location_id), Parameter::Text(target.into())]).await
}

/// The next due times of a running schedule from `next_due_at` on, as the scheduler works them out.
pub(crate) fn upcoming_times(
    schedule: Option<Schedule>,
    next_due_at: Option<DateTime<Utc>>,
) -> Result<Vec<DateTime<Utc>>, ControlError> {
    let (Some(schedule), Some(first)) = (schedule, next_due_at) else {
        return Ok(Vec::new());
    };
    let mut times: Vec<DateTime<Utc>> = vec![first];
    while times.len() < UPCOMING_TIMES {
        let Some(next) = next_schedule_time(&schedule, times[times.len() - 1])? else {
            break;
        };
        times.push(next);
    }
    Ok(times)
}
