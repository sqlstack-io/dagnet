//! Keep source positions through validation, then publish only resolved amounts and limits.
use crate::rules::constants::{GROUP_KEYS, JOB_KEYS, JOB_SETTINGS_KEYS, POOLS_KEY};
use crate::rules::main::{
    check_job_key::check_job_key, check_pools::check_pools, pool_amount::pool_amount,
    resolve_pools::resolve_pools,
};
use crate::rules::models::{PoolLimits, Problem};
use crate::standalone::constants::DECLARATION_CODE;
use std::collections::BTreeMap;
use toml::de::{DeTable, DeValue};

pub fn check_run(
    (file, text): (&str, &str),
    group: bool,
    limits: &PoolLimits,
    target: &str,
) -> Result<BTreeMap<String, BTreeMap<String, u32>>, String> {
    let error = |offset: usize, problem: Problem| {
        let prefix = &text[..offset];
        let line = prefix.matches('\n').count() + 1;
        let column = prefix
            .rsplit('\n')
            .next()
            .unwrap_or_default()
            .chars()
            .count()
            + 1;
        format!(
            "error[{DECLARATION_CODE}] {file}:{line}:{column}: {} {}",
            problem.message,
            problem.help.unwrap_or_default()
        )
    };
    let parsed = DeTable::parse(text).map_err(|e| {
        error(
            e.span().map_or(0, |span| span.start),
            Problem::plain(e.message()),
        )
    })?;
    let table = parsed.get_ref();
    let (kind, allowed): (&str, &[&str]) = if group {
        ("job group", &GROUP_KEYS)
    } else {
        ("job", &JOB_KEYS)
    };
    for key in table.keys() {
        check_job_key(key.get_ref(), allowed, kind).map_err(|e| error(key.span().start, e))?;
    }
    let name = table
        .get("name")
        .ok_or_else(|| error(0, Problem::plain("missing name")))?;
    let DeValue::String(label) = name.get_ref() else {
        return Err(error(
            name.span().start,
            Problem::plain("expected a string name"),
        ));
    };
    let targets = run_targets(table, &error)?;
    let amounts = run_amounts(table, &error)?;
    check_pools(
        (kind, label),
        &targets,
        &amounts,
        (limits, "dagnet_project.toml"),
    )
    .map_err(|e| error(name.span().start, e))?;
    Ok(resolve_pools(&amounts, limits, target)
        .map(|(pool, amount, limit)| {
            (
                pool.to_owned(),
                BTreeMap::from([("amount".to_owned(), amount), ("limit".to_owned(), limit)]),
            )
        })
        .collect())
}

fn run_targets(
    table: &DeTable<'_>,
    error: &impl Fn(usize, Problem) -> String,
) -> Result<Vec<String>, String> {
    let mut targets: Vec<String> = Vec::new();
    if let Some(value) = table.get("targets") {
        let DeValue::Array(items) = value.get_ref() else {
            return Err(error(
                value.span().start,
                Problem::plain("targets must be a list"),
            ));
        };
        for item in items.iter() {
            let DeValue::String(t) = item.get_ref() else {
                return Err(error(
                    item.span().start,
                    Problem::plain("expected a target name"),
                ));
            };
            targets.push(t.to_string());
        }
    }
    Ok(targets)
}

fn run_amounts(
    table: &DeTable<'_>,
    error: &impl Fn(usize, Problem) -> String,
) -> Result<BTreeMap<String, u32>, String> {
    for (section, keys) in [
        ("settings", JOB_SETTINGS_KEYS),
        ("retry", &["attempts", "delay_seconds"]),
        ("schedule", &["cron", "timezone", "calendar", "starts_at"]),
    ] {
        if let Some(value) = table.get(section) {
            let DeValue::Table(entries) = value.get_ref() else {
                return Err(error(
                    value.span().start,
                    Problem::plain(format!("{section} must be a mapping")),
                ));
            };
            for key in entries.keys() {
                check_job_key(key.get_ref(), keys, section)
                    .map_err(|e| error(key.span().start, e))?;
            }
        }
    }
    let mut amounts: BTreeMap<String, u32> = BTreeMap::new();
    if let Some(value) = table.get(POOLS_KEY) {
        let DeValue::Table(entries) = value.get_ref() else {
            return Err(error(
                value.span().start,
                Problem::plain("pools must be a mapping"),
            ));
        };
        for (key, amount) in entries {
            let pool = key.get_ref();
            let invalid = || {
                error(
                    amount.span().start,
                    Problem::plain(format!("pools.{pool} must be an integer")),
                )
            };
            let DeValue::Integer(n) = amount.get_ref() else {
                return Err(invalid());
            };
            let number = i64::from_str_radix(n.as_str(), n.radix()).map_err(|_| invalid())?;
            amounts.insert(
                pool.to_string(),
                pool_amount(pool, number).map_err(|e| error(amount.span().start, e))?,
            );
        }
    }
    Ok(amounts)
}
