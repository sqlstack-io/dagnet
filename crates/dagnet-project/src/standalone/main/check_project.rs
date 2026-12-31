//! Validate each document before the local overlay can hide an invalid setting.
use crate::rules::constants::{
    JOB_CONCURRENCY_LIMITS_KEY, LOCAL_KEYS, PROJECT_KEYS, SETTINGS_KEYS, TARGET_KEYS,
};
use crate::rules::main::mapping::mapping as table;
use crate::rules::main::{check_control::check_control, check_settings::check_settings};
use crate::rules::main::{check_keys::check_keys, job_concurrency_limits::job_concurrency_limits};
use crate::rules::models::{JobConcurrencyLimits, Problem};
use crate::standalone::constants::PROJECT_CODE;
use dagnet_discovery::models::ConfigValue;
use dagnet_discovery::toml::main::load_toml::load_toml;

fn settings(value: &ConfigValue, label: &str) -> Result<(), Problem> {
    for field in ["name", "target", "default_target", "env_file"] {
        let Some(item) = value.get(field) else {
            continue;
        };
        let target = matches!(field, "target" | "default_target");
        if !matches!(item, ConfigValue::String(s) if !target || !s.trim().is_empty()) {
            let expected = if target {
                "a non-empty string"
            } else {
                "a string"
            };
            return Err(
                Problem::plain(format!("{label}.{field} must be {expected}"))
                    .at(format!("{label}.{field}")),
            );
        }
    }
    for (key, item) in table(value.get("vars"), &format!("{label}.vars"))? {
        if let ConfigValue::String(name) = key {
            crate::rules::main::undated::undated(name, item)
                .map_err(|e| e.at(format!("{label}.vars.{name}")))?;
        }
    }
    check_settings(value, label)
}

fn document(text: &str, local: bool) -> Result<JobConcurrencyLimits, Problem> {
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
    if let Some(control) = root.get("control") {
        check_control(control, None)?;
    }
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
        allowed.retain(|key| !matches!(*key, JOB_CONCURRENCY_LIMITS_KEY | "control" | "env_file"));
    }
    for (key, target) in table(root.get("targets"), "targets")? {
        let ConfigValue::String(name) = key else {
            return Err(Problem::plain("targets requires string keys"));
        };
        let label = format!("targets.{name}");
        check_keys(table(Some(target), &label)?, &allowed, &label)?;
        settings(target, &label)?;
        if let Some(control) = target.get("control") {
            check_control(control, Some(name))?;
        }
        let limits = format!("{label}.execution_limits");
        if let Some(section) = target.get("execution_limits") {
            check_settings(section, &limits)?;
        }
        check_keys(
            table(target.get("execution_limits"), &limits)?,
            &["max_duration", "cancel_grace"],
            &limits,
        )?;
    }
    job_concurrency_limits(&root)
}

pub fn check_project(project: &str, local: Option<&str>) -> Result<JobConcurrencyLimits, String> {
    let read = |text: &str, file: &str, local: bool| {
        document(text, local).map_err(|e| {
            let path = e
                .path
                .strip_prefix("project.")
                .or_else(|| e.path.strip_prefix("local."))
                .unwrap_or(&e.path);
            let location = crate::rules::main::source_position::source_position(text, path)
                .map(|p| format!(":{}:{}", p.line, p.column))
                .unwrap_or_default();
            let mut message = format!("error[{PROJECT_CODE}] {file}{location}: {}", e.message);
            if let Some(help) = e.help
                && !help.starts_with("supported keys:")
            {
                message.push(' ');
                message.push_str(&help);
            }
            message
        })
    };
    let limits = read(project, "dagnet_project.toml", false)?;
    if let Some(text) = local {
        read(text, "dagnet_local.toml", true)?;
    }
    Ok(limits)
}
