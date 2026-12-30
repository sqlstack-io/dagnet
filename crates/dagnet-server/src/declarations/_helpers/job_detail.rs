//! Display projections of a declaration: job concurrency limits against this server's caps and the settings a reader sees.

use std::collections::{BTreeMap, BTreeSet};
use std::num::NonZeroU32;

use serde_json::Value;

use crate::declarations::constants::{CONCURRENCY_SETTING, IGNORE_AUDIT_FAILURES_SETTING};
use crate::declarations::models::{
    DeclarationSource, JobConcurrencyLimitUse, JobConcurrencySlots, JobDefinition, JobDetailRecord,
    StoredJob,
};
use crate::declarations::types::{PublishedGroups, PublishedReadHost};
use crate::groups::main::members_in_order::members_in_order;
use crate::runs::models::RunKind;

/// The job concurrency limits a declaration takes, keyed by name.
pub(crate) type DeclaredJobConcurrencyLimits<'a> =
    (&'a str, &'a BTreeMap<String, JobConcurrencySlots>);

/// The caps of this server's sandbox worker for the job's location and target, by job concurrency limit.
pub(crate) type Caps = BTreeMap<String, NonZeroU32>;

/// Each job concurrency limit `job` takes, with its slots, this server's limit, and the other declarations in `all` taking it.
pub(crate) fn job_concurrency_limit_uses<W: Default + PartialEq>(
    (job_key, job): (&str, &JobDefinition<W>),
    all: &[DeclaredJobConcurrencyLimits<'_>],
    caps: &Caps,
) -> Vec<JobConcurrencyLimitUse> {
    let mut uses: Vec<JobConcurrencyLimitUse> = Vec::new();
    for (job_concurrency_limit, slots) in &job.job_concurrency_limits {
        let cap = caps.get(job_concurrency_limit).map(|cap| cap.get());
        let server_limit = cap.map_or(slots.limit.get(), |cap| cap.min(slots.limit.get()));
        uses.push(JobConcurrencyLimitUse {
            job_concurrency_limit: job_concurrency_limit.clone(),
            amount: slots.amount.get(),
            limit: slots.limit.get(),
            cap,
            server_limit,
            clamped: slots.amount.get() > server_limit,
            shared_with: sharing(job_concurrency_limit, job_key, all),
        });
    }
    uses
}

/// The declarations in `all` other than `job_key` that take `job_concurrency_limit`.
fn sharing(
    job_concurrency_limit: &str,
    job_key: &str,
    all: &[DeclaredJobConcurrencyLimits<'_>],
) -> BTreeSet<String> {
    let mut shared: BTreeSet<String> = BTreeSet::new();
    for (other, job_concurrency_limits) in all {
        if *other != job_key && job_concurrency_limits.contains_key(job_concurrency_limit) {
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

/// `job` as a reader sees it among the target's `stored` jobs and its snapshot's `groups`, its job concurrency limits against this server's `caps`.
pub(crate) fn job_detail<H: PublishedReadHost>(
    (job, stored, groups): JobAmong<'_, H::Work>,
    (values, cursor_type, declaration): (bool, Option<String>, Option<DeclarationSource>),
    caps: &Caps,
) -> JobDetailRecord<H::ShownWork, H::Variables> {
    let job_key = job.job_key.as_str();
    let definition = &job.definition_json;
    let all: Vec<DeclaredJobConcurrencyLimits<'_>> = stored
        .iter()
        .map(|other| {
            (
                other.job_key.as_str(),
                &other.definition_json.job_concurrency_limits,
            )
        })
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
        job_concurrency_limits: job_concurrency_limit_uses((job_key, definition), &all, caps),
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
