//! Job and trigger reads inside a caller's transaction, so authorization and results share one view.

use uuid::Uuid;

use crate::declarations::_helpers::job_detail::{
    Caps, DeclaredPools, ignores_audit_failures, pool_uses, run_concurrency,
};
use crate::declarations::models::{JobRecord, PoolUse, ProviderRecord, StoredJob};
use crate::declarations::types::PublishedReadHost;
use dagnet_store::store::errors::ControlError;
use dagnet_store::store::main::query_records::query_records;
use dagnet_store::store::models::{ControlTransaction, Parameter};

/// The target's current jobs and groups, each pool against this server's `caps`.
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
    let declared: Vec<DeclaredPools<'_>> = stored
        .iter()
        .map(|job| (job.job_key.as_str(), &job.definition_json.pools))
        .collect();
    let pools: Vec<Vec<PoolUse>> = stored
        .iter()
        .map(|job| pool_uses((&job.job_key, &job.definition_json), &declared, caps))
        .collect();
    let jobs: Vec<JobRecord<H::ShownWork>> = stored
        .into_iter()
        .zip(pools)
        .map(|(job, pools)| JobRecord {
            concurrency: run_concurrency(&job.definition_json),
            ignore_audit_failures: ignores_audit_failures(&job.definition_json),
            work: H::shown_work(&job.definition_json.work),
            resolved_concurrency: job.definition_json.resolved_concurrency,
            job_key: job.job_key,
            kind: job.kind,
            description: job.definition_json.description,
            selection: job.definition_json.selection,
            pools,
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

/// `provider` with the current jobs that select any of its nodes, and the nodes each selects.
pub(crate) fn with_provider_jobs<S>(
    mut provider: ProviderRecord,
    jobs: &[JobRecord<S>],
) -> ProviderRecord {
    provider.jobs.clear();
    provider.job_nodes.clear();
    for job in jobs {
        let selected: std::collections::BTreeSet<&String> = job.selection.iter().collect();
        let matched: Vec<String> = provider
            .nodes
            .iter()
            .filter(|key| selected.contains(key))
            .cloned()
            .collect();
        if !matched.is_empty() {
            provider.jobs.push(job.job_key.clone());
            provider.job_nodes.insert(job.job_key.clone(), matched);
        }
    }
    provider
}
