//! Validate each document before the local overlay can hide an invalid setting.
use crate::rules::constants::{LOCAL_KEYS, POOLS_KEY, PROJECT_KEYS, SETTINGS_KEYS, TARGET_KEYS};
use crate::rules::main::mapping::mapping as table;
use crate::rules::main::{check_keys::check_keys, pool_limits::pool_limits};
use crate::rules::models::{PoolLimits, Problem};
use crate::standalone::constants::PROJECT_CODE;
use dagnet_discovery::models::ConfigValue;
use dagnet_discovery::toml::main::load_toml::load_toml;

fn settings(value: &ConfigValue, label: &str) -> Result<(), Problem> {
    for (key, item) in table(value.get("vars"), &format!("{label}.vars"))? {
        if let ConfigValue::String(name) = key {
            crate::rules::main::undated::undated(name, item)
                .map_err(|e| e.at(format!("{label}.vars.{name}")))?;
        }
    }
    if let Some(n) = value.get("concurrency")
        && !matches!(n, ConfigValue::Integer(1..))
    {
        return Err(Problem::plain(format!("{label}.concurrency must be >= 1")));
    }
    Ok(())
}

fn document(text: &str, local: bool) -> Result<PoolLimits, Problem> {
    let root = load_toml(text).map_err(|e| {
        Problem::plain(format!(
            "{}:{}: {}",
            e.line.unwrap_or(1),
            e.column.unwrap_or(1),
            e.message
        ))
    })?;
    let keys = if local {
        LOCAL_KEYS.to_vec()
    } else {
        [PROJECT_KEYS, &["resource_profiles"]].concat()
    };
    check_keys(
        table(Some(&root), "project")?,
        &keys,
        if local { "local" } else { "project" },
    )?;
    settings(&root, "project")?;
    if let Some(section) = root.get("settings") {
        check_keys(table(Some(section), "settings")?, SETTINGS_KEYS, "settings")?;
        settings(section, "settings")?;
    }
    check_keys(
        table(root.get("janitor"), "janitor")?,
        &[
            "enabled",
            "delete_tracked_only",
            "exclude_patterns",
            "retention_days",
            "archive_retention_days",
        ],
        "janitor",
    )?;
    let mut allowed = TARGET_KEYS.to_vec();
    allowed.push("artifact_store");
    if local {
        allowed.retain(|key| *key != POOLS_KEY);
    }
    for (key, target) in table(root.get("targets"), "targets")? {
        let ConfigValue::String(name) = key else {
            return Err(Problem::plain("targets requires string keys"));
        };
        let label = format!("targets.{name}");
        check_keys(table(Some(target), &label)?, &allowed, &label)?;
        settings(target, &label)?;
        let limits = format!("{label}.execution_limits");
        check_keys(
            table(target.get("execution_limits"), &limits)?,
            &["max_duration", "cancel_grace"],
            &limits,
        )?;
    }
    pool_limits(&root)
}

pub fn check_project(project: &str, local: Option<&str>) -> Result<PoolLimits, String> {
    let read = |text: &str, file: &str, local: bool| {
        document(text, local).map_err(|e| {
            format!(
                "error[{PROJECT_CODE}] {file}: {} {}",
                e.message,
                e.help.unwrap_or_default()
            )
        })
    };
    let limits = read(project, "dagnet_project.toml", false)?;
    if let Some(text) = local {
        read(text, "dagnet_local.toml", true)?;
    }
    Ok(limits)
}
