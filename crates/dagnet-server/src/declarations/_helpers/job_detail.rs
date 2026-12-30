//! Display projections of a declaration: pools against this server's caps and the settings a reader sees.

use std::collections::{BTreeMap, BTreeSet};
use std::num::NonZeroU32;

use serde_json::Value;

use crate::declarations::constants::{CONCURRENCY_SETTING, IGNORE_AUDIT_FAILURES_SETTING};
use crate::declarations::models::{
    DeclarationSource, JobDefinition, JobDetailRecord, PoolSlots, PoolUse, StoredJob,
};
use crate::declarations::types::{PublishedGroups, PublishedReadHost};
use crate::groups::main::members_in_order::members_in_order;
use crate::runs::models::RunKind;

/// The pools a declaration takes, keyed by name.
pub(crate) type DeclaredPools<'a> = (&'a str, &'a BTreeMap<String, PoolSlots>);

/// The caps of this server's sandbox worker for the job's location and target, by pool.
pub(crate) type Caps = BTreeMap<String, NonZeroU32>;

/// Each pool `job` takes, with its slots, this server's limit, and the other declarations in `all` taking it.
pub(crate) fn pool_uses<W: Default + PartialEq>(
    (job_key, job): (&str, &JobDefinition<W>),
    all: &[DeclaredPools<'_>],
    caps: &Caps,
) -> Vec<PoolUse> {
    let mut uses: Vec<PoolUse> = Vec::new();
    for (pool, slots) in &job.pools {
        let cap = caps.get(pool).map(|cap| cap.get());
        let server_limit = cap.map_or(slots.limit.get(), |cap| cap.min(slots.limit.get()));
        uses.push(PoolUse {
            pool: pool.clone(),
            amount: slots.amount.get(),
            limit: slots.limit.get(),
            cap,
            server_limit,
            clamped: slots.amount.get() > server_limit,
            shared_with: sharing(pool, job_key, all),
        });
    }
    uses
}

/// The declarations in `all` other than `job_key` that take `pool`.
fn sharing(pool: &str, job_key: &str, all: &[DeclaredPools<'_>]) -> BTreeSet<String> {
    let mut shared: BTreeSet<String> = BTreeSet::new();
    for (other, pools) in all {
        if *other != job_key && pools.contains_key(pool) {
            shared.insert((*other).to_owned());
        }
    }
    shared
}

/// The job's own `ignore_audit_failures` setting, when it sets one.
pub(crate) fn ignores_audit_failures<W: Default + PartialEq>(
    job: &JobDefinition<W>,
) -> Option<bool> {
    job.settings
        .get(IGNORE_AUDIT_FAILURES_SETTING)
        .and_then(Value::as_bool)
}

/// The job's own `concurrency` setting, when it is a whole number.
pub(crate) fn run_concurrency<W: Default + PartialEq>(job: &JobDefinition<W>) -> Option<u64> {
    job.settings
        .get(CONCURRENCY_SETTING)
        .and_then(Value::as_u64)
}

/// A job, the target's stored jobs it is among, and its snapshot's groups.
type JobAmong<'a, W> = (&'a StoredJob<W>, &'a [StoredJob<W>], &'a PublishedGroups<W>);

/// `job` as a reader sees it among the target's `stored` jobs and its snapshot's `groups`, its pools against this server's `caps`.
pub(crate) fn job_detail<H: PublishedReadHost>(
    (job, stored, groups): JobAmong<'_, H::Work>,
    (values, cursor_type, declaration): (bool, Option<String>, Option<DeclarationSource>),
    caps: &Caps,
) -> JobDetailRecord<H::ShownWork, H::Variables> {
    let job_key = job.job_key.as_str();
    let definition = &job.definition_json;
    let all: Vec<DeclaredPools<'_>> = stored
        .iter()
        .map(|other| (other.job_key.as_str(), &other.definition_json.pools))
        .collect();
    let (settings, variables) = H::shown_settings(definition, values);
    let member_of: BTreeSet<String> = groups
        .iter()
        .filter(|(_, group)| group.jobs.contains_key(job_key))
        .map(|(name, _)| name.clone())
        .collect();
    let members = match job.kind {
        RunKind::JobGroup => groups
            .get(job_key)
            .map(members_in_order)
            .unwrap_or_default(),
        _ => Vec::new(),
    };
    JobDetailRecord {
        job_key: job_key.into(),
        kind: job.kind,
        description: definition.description.clone(),
        snapshot_id: job.snapshot_id,
        selection: definition.selection.clone(),
        pools: pool_uses((job_key, definition), &all, caps),
        concurrency: run_concurrency(definition),
        ignore_audit_failures: ignores_audit_failures(definition),
        resolved_concurrency: definition.resolved_concurrency,
        settings,
        variables,
        members,
        member_of,
        select: definition.select.clone(),
        exclude: definition.exclude.clone(),
        targets: definition.targets.clone(),
        declared_at: definition.declared_at.clone(),
        declaration,
        cursor_type,
        owner: definition.owner.clone(),
        overlap: definition.overlap,
        on_failure: definition.on_failure,
        work: H::shown_work(&definition.work),
    }
}
