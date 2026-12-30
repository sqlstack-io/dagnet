//! Resolve each target's overrides only after validating the project policy.
use crate::rules::constants::{JOB_CONCURRENCY_LIMITS_KEY, MAX_JOB_CONCURRENCY_LIMIT};
use crate::rules::main::mapping::mapping;
use crate::rules::models::{JobConcurrencyLimits, Problem};
use dagnet_discovery::models::ConfigValue;
use std::collections::BTreeMap;

fn load_job_concurrency_limits(
    value: Option<&ConfigValue>,
    label: &str,
) -> Result<BTreeMap<String, u32>, Problem> {
    let mut limits: BTreeMap<String, u32> = BTreeMap::new();
    for (key, value) in mapping(value, label)? {
        let ConfigValue::String(name) = key else {
            return Err(Problem::plain(format!("{label} requires string keys")));
        };
        if name.is_empty()
            || !name
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-'))
        {
            return Err(Problem::plain(format!(
                "{label}.{name} must be named with letters, digits, '_' and '-'"
            ))
            .at(format!("{label}.{name}")));
        }
        let invalid = || {
            Problem::plain(format!(
                "{label}.{name} must be the job concurrency limit, a whole number of slots from 1 to {MAX_JOB_CONCURRENCY_LIMIT}, such as {name} = 1"
            )).at(format!("{label}.{name}"))
        };
        let limit = match value {
            ConfigValue::Integer(n) if (1..=MAX_JOB_CONCURRENCY_LIMIT).contains(n) => {
                u32::try_from(*n).map_err(|_| invalid())?
            }
            _ => return Err(invalid()),
        };
        limits.insert(name.clone(), limit);
    }
    Ok(limits)
}

pub fn job_concurrency_limits(project: &ConfigValue) -> Result<JobConcurrencyLimits, Problem> {
    let mut limits = JobConcurrencyLimits {
        declared: load_job_concurrency_limits(
            project.get(JOB_CONCURRENCY_LIMITS_KEY),
            JOB_CONCURRENCY_LIMITS_KEY,
        )?,
        targets: BTreeMap::new(),
    };
    for (key, target) in mapping(project.get("targets"), "targets")? {
        let ConfigValue::String(name) = key else {
            return Err(Problem::plain("targets requires string keys"));
        };
        let table = format!("targets.{name}");
        mapping(Some(target), &table)?;
        let label = format!("{table}.{JOB_CONCURRENCY_LIMITS_KEY}");
        let overrides =
            load_job_concurrency_limits(target.get(JOB_CONCURRENCY_LIMITS_KEY), &label)?;
        if let Some(job_concurrency_limit) =
            overrides.keys().find(|k| !limits.declared.contains_key(*k))
        {
            return Err(Problem {
                rule: crate::rules::models::Rule::UndeclaredJobConcurrencyLimit,
                path: format!("{label}.{job_concurrency_limit}"),
                allowed: limits.declared.keys().cloned().collect(),
                message: format!(
                    "{label}.{job_concurrency_limit} changes a job concurrency limit [{JOB_CONCURRENCY_LIMITS_KEY}] does not declare"
                ),
                help: Some(format!(
                    "declare it first, such as [{JOB_CONCURRENCY_LIMITS_KEY}] {job_concurrency_limit} = 1"
                )),
            });
        }
        let mut effective = limits.declared.clone();
        effective.extend(overrides);
        limits.targets.insert(name.clone(), effective);
    }
    Ok(limits)
}
