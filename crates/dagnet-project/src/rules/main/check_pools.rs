//! A run must fit every target it can run in, even when only publishing one target.
use crate::rules::models::{PoolLimits, Problem};
use std::collections::BTreeMap;

pub fn check_pools(
    (kind, name): (&str, &str),
    targets: &[String],
    amounts: &BTreeMap<String, u32>,
    (limits, project): (&PoolLimits, &str),
) -> Result<(), Problem> {
    for (pool, amount) in amounts {
        if !limits.declared.contains_key(pool) {
            let declare = format!("declare it with its limit, such as {pool} = 1");
            let help = if limits.declared.is_empty() {
                format!("the project declares no pools; {declare}")
            } else {
                format!(
                    "declared pools: {}; or {declare}",
                    limits
                        .declared
                        .keys()
                        .cloned()
                        .collect::<Vec<_>>()
                        .join(", ")
                )
            };
            return Err(Problem {
                rule: crate::rules::models::Rule::UndeclaredPool,
                path: format!("pools.{pool}"),
                allowed: limits.declared.keys().cloned().collect(),
                message: format!(
                    "{kind} '{name}' uses pool '{pool}', which [pools] in {project} does not declare"
                ),
                help: Some(help),
            });
        }
        let check = |target: Option<&str>| {
            let limit = target.map_or(&limits.declared, |t| limits.on(t))[pool];
            if *amount <= limit {
                return Ok(());
            }
            let (on, table) = target.map_or_else(
                || (String::new(), "[pools]".to_owned()),
                |t| (format!(" on target '{t}'"), format!("[targets.{t}.pools]")),
            );
            Err(Problem {
                rule: crate::rules::models::Rule::ExcessAmount,
                path: format!("pools.{pool}"),
                allowed: Vec::new(),
                message: format!(
                    "{kind} '{name}' takes {amount} slots of pool '{pool}', more than its limit of {limit}{on}"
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
