//! A run must fit every target it can run in, even when only publishing one target.
use crate::rules::models::{JobConcurrencyLimits, Problem};
use std::collections::BTreeMap;

pub fn check_job_concurrency_limits(
    (kind, name): (&str, &str),
    targets: &[String],
    amounts: &BTreeMap<String, u32>,
    (limits, project): (&JobConcurrencyLimits, &str),
) -> Result<(), Problem> {
    for (job_concurrency_limit, amount) in amounts {
        if !limits.declared.contains_key(job_concurrency_limit) {
            let declare = format!("declare it with its limit, such as {job_concurrency_limit} = 1");
            let help = if limits.declared.is_empty() {
                format!("the project declares no job concurrency limits; {declare}")
            } else {
                format!(
                    "declared job concurrency limits: {}; or {declare}",
                    limits
                        .declared
                        .keys()
                        .cloned()
                        .collect::<Vec<_>>()
                        .join(", ")
                )
            };
            return Err(Problem {
                rule: crate::rules::models::Rule::UndeclaredJobConcurrencyLimit,
                path: format!("job_concurrency_limits.{job_concurrency_limit}"),
                allowed: limits.declared.keys().cloned().collect(),
                message: format!(
                    "{kind} '{name}' uses job concurrency limit '{job_concurrency_limit}', which [job_concurrency_limits] in {project} does not declare"
                ),
                help: Some(help),
            });
        }
        let check = |target: Option<&str>| {
            let limit = target.map_or(&limits.declared, |t| limits.on(t))[job_concurrency_limit];
            if *amount <= limit {
                return Ok(());
            }
            let (on, table) = target.map_or_else(
                || (String::new(), "[job_concurrency_limits]".to_owned()),
                |t| {
                    (
                        format!(" on target '{t}'"),
                        format!("[targets.{t}.job_concurrency_limits]"),
                    )
                },
            );
            Err(Problem {
                rule: crate::rules::models::Rule::ExcessAmount,
                path: format!("job_concurrency_limits.{job_concurrency_limit}"),
                allowed: Vec::new(),
                message: format!(
                    "{kind} '{name}' takes {amount} slots under job concurrency limit '{job_concurrency_limit}', more than its limit of {limit}{on}"
                ),
                help: Some(format!(
                    "take at most {limit}, or raise the limit in {table}"
                )),
            })
        };
        if targets.is_empty() {
            check(None)?;
            for target in limits.targets.keys() {
                check(Some(target))?;
            }
        } else {
            for target in targets {
                check(Some(target))?;
            }
        }
    }
    Ok(())
}
