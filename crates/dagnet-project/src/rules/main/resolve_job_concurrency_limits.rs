//! A run must fit every target it can run in, even when only publishing one target.
use crate::rules::models::JobConcurrencyLimits;
use std::collections::BTreeMap;

pub fn resolve_job_concurrency_limits<'a>(
    amounts: &'a BTreeMap<String, u32>,
    limits: &'a JobConcurrencyLimits,
    target: &str,
) -> impl Iterator<Item = (&'a str, u32, u32)> {
    let effective = limits.on(target);
    amounts
        .iter()
        .map(move |(name, amount)| (name.as_str(), *amount, effective[name]))
}
