use crate::declarations::models::JobDefinition;
use crate::groups::models::JobGroupDefinition;
use dagnet_store::store::errors::ControlError;
use std::collections::BTreeMap;
use std::num::NonZeroU32;
/// Every declaration limits each of its groups alike, every wait reason names known nodes, and every `start_by`, `not_before` and exclusion can be honoured.
pub fn limits_and_reasons<W: Default + PartialEq, N>(
    jobs: &BTreeMap<String, JobDefinition<W>>,
    groups: &BTreeMap<String, JobGroupDefinition<JobDefinition<W>>>,
    nodes: &BTreeMap<String, N>,
) -> Result<(), ControlError> {
    let mut limits: BTreeMap<String, NonZeroU32> = BTreeMap::new();
    for (name, job) in jobs {
        limits = same_limits(name, job, limits)?;
    }
    for (name, group) in groups {
        limits = same_limits(name, &group.job, limits)?;
        if !known_reasons(group, nodes) {
            return Err(ControlError::Invalid(format!(
                "group {name} has wait reasons outside its members' waits or the snapshot"
            )));
        }
        if let Some(member) = group.unusable_start_by() {
            return Err(ControlError::Invalid(format!(
                "group {name}: start_by of {member} needs on_failure = \"run\" and a time of day as HH:MM in an IANA time zone"
            )));
        }
        if let Some(member) = group.unusable_not_before() {
            return Err(ControlError::Invalid(format!(
                "group {name}: not_before of {member} needs a time of day as HH:MM in an IANA time zone"
            )));
        }
        if let Some(member) = group.unusable_exclusion() {
            return Err(ControlError::Invalid(format!(
                "group {name}: wait_for exclude of {member} names itself, a job it waits for, or a job outside the group"
            )));
        }
    }
    Ok(())
}

/// `limits` with the declaration's own: no amount above its job concurrency limit, and one limit per job concurrency limit.
fn same_limits<W: Default + PartialEq>(
    name: &str,
    job: &JobDefinition<W>,
    mut limits: BTreeMap<String, NonZeroU32>,
) -> Result<BTreeMap<String, NonZeroU32>, ControlError> {
    for (job_concurrency_limit, slots) in &job.job_concurrency_limits {
        if slots.amount > slots.limit {
            return Err(ControlError::Invalid(format!(
                "{name} takes more slots under job concurrency limit {job_concurrency_limit} than its limit"
            )));
        }
        if *limits
            .entry(job_concurrency_limit.clone())
            .or_insert(slots.limit)
            != slots.limit
        {
            return Err(ControlError::Invalid(format!(
                "job concurrency limit {job_concurrency_limit} has conflicting values"
            )));
        }
    }
    Ok(limits)
}

/// Wait reasons are shown, never scheduled by: each names a wait of its member and two snapshot nodes.
fn known_reasons<J, N>(group: &JobGroupDefinition<J>, nodes: &BTreeMap<String, N>) -> bool {
    for (member, reasons) in &group.wait_reasons {
        let Some(waits) = group.jobs.get(member) else {
            return false;
        };
        for reason in reasons {
            let excluded = group
                .not_waited_for
                .get(member)
                .is_some_and(|excluded| excluded.contains(&reason.upstream_job));
            if !(waits.contains(&reason.upstream_job) || excluded)
                || !nodes.contains_key(&reason.from_node)
                || !nodes.contains_key(&reason.to_node)
            {
                return false;
            }
        }
    }
    true
}
