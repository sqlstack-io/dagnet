//! Check all declarations, including those not selected for this invocation.
use crate::orchestration_files::models::{FilePosition, ScheduleSource};
use crate::rules::constants::JOB_SETTINGS_KEYS;
use crate::rules::main::{
    check_job_concurrency_limits::check_job_concurrency_limits, check_keys::check_keys,
    check_settings::check_settings, mapping::mapping,
    resolve_job_concurrency_limits::resolve_job_concurrency_limits, undated::undated,
};
use crate::rules::models::{JobConcurrencyLimits, Problem};
use crate::standalone::_helpers::declaration::read_declaration;
use crate::standalone::constants::DECLARATION_CODE;
use dagnet_discovery::models::ConfigValue;
use dagnet_discovery::toml::main::load_toml::load_toml;
use std::collections::{BTreeMap, BTreeSet};

fn job(value: &ConfigValue) -> Result<(), Problem> {
    if let Some(cleanup) = value.get("janitor") {
        check_keys(
            mapping(Some(cleanup), "janitor")?,
            &[
                "retention_days",
                "archive_retention_days",
                "exclude_patterns",
                "delete_tracked_only",
            ],
            "janitor",
        )?;
        for key in ["select", "exclude", "retry", "settings", "clone"] {
            if value.get(key).is_some() {
                return Err(Problem::plain(format!("a janitor job cannot set {key}")).at(key));
            }
        }
        return Ok(());
    }
    if value.get("clone").is_some() {
        return Err(Problem::plain("standalone jobs do not support clone").at("clone"));
    }
    if !matches!(value.get("select"), Some(ConfigValue::String(s)) if !s.trim().is_empty()) {
        return Err(Problem::plain("select must be a non-empty string").at("select"));
    }
    if let Some(item) = value.get("exclude")
        && !matches!(item, ConfigValue::String(_))
    {
        return Err(Problem::plain("exclude must be a string").at("exclude"));
    }
    if let Some(settings) = value.get("settings") {
        check_keys(
            mapping(Some(settings), "settings")?,
            JOB_SETTINGS_KEYS,
            "settings",
        )?;
        check_settings(settings, "settings")?;
        if let Some(values) = settings.get("resources")
            && !matches!(values, ConfigValue::List(items) if items.iter().all(|item| matches!(item, ConfigValue::String(s) if !s.trim().is_empty())))
        {
            return Err(
                Problem::plain("settings.resources must be a list of non-empty strings")
                    .at("settings.resources"),
            );
        }
        for key in ["fail_fast", "no_cache", "reuse"] {
            if let Some(item) = settings.get(key)
                && !matches!(item, ConfigValue::Bool(_))
            {
                return Err(
                    Problem::plain(format!("settings.{key} must be true or false"))
                        .at(format!("settings.{key}")),
                );
            }
        }
        for (key, item) in mapping(settings.get("vars"), "settings.vars")? {
            if let ConfigValue::String(name) = key {
                undated(name, item).map_err(|e| e.at(format!("settings.vars.{name}")))?;
            }
        }
    }
    Ok(())
}

fn read_job(text: &str) -> Result<Option<toml::Value>, Problem> {
    let value = load_toml(text).map_err(|e| Problem::plain(e.message))?;
    job(&value)?;
    if value.get("container_limits").is_none() {
        return Ok(None);
    }
    let mut root = text
        .parse::<toml::Table>()
        .map_err(|e| Problem::plain(e.message()))?;
    Ok(root.remove("container_limits"))
}

pub fn check_run(
    (file, text): (&str, &str),
    (group, jobs): (bool, &mut BTreeSet<String>),
    (limits, target): (&JobConcurrencyLimits, &str),
    validate: impl FnOnce(
        Option<(&str, &str)>,
        Option<&str>,
        Option<toml::Value>,
    ) -> Result<(), Problem>,
) -> Result<BTreeMap<String, BTreeMap<String, u32>>, String> {
    let error = |p: FilePosition, message: String, help: Option<String>| {
        format!(
            "error[{DECLARATION_CODE}] {file}:{}:{}: {message} {}",
            p.line,
            p.column,
            help.unwrap_or_default()
        )
    };
    let run =
        read_declaration(text, group, jobs).map_err(|e| error(e.position, e.message, e.help))?;
    let invalid = |e: Problem| {
        error(
            crate::rules::main::source_position::source_position(text, &e.path)
                .unwrap_or(run.name.position),
            e.message,
            e.help,
        )
    };
    let resources = if group {
        None
    } else {
        jobs.insert(run.name.value.clone());
        read_job(text).map_err(invalid)?
    };
    let mut cron = None;
    let mut starts_at = None;
    if let Some(schedule) = &run.schedule {
        let ScheduleSource::Cron(expr) = &schedule.source else {
            return Err(invalid(
                Problem::plain("standalone schedules require cron instead of calendar")
                    .at("schedule.calendar"),
            ));
        };
        cron = Some((expr.value.as_str(), schedule.timezone.value.as_str()));
        starts_at = schedule.starts_at.as_ref().map(|v| v.value.as_str());
    }
    validate(cron, starts_at, resources).map_err(invalid)?;
    if let Some(name) = run
        .targets
        .iter()
        .find(|name| !limits.targets.contains_key(*name))
    {
        return Err(invalid(
            Problem::plain(format!("unknown target '{name}'")).at("targets"),
        ));
    }
    let kind = if group { "job group" } else { "job" };
    check_job_concurrency_limits(
        (kind, &run.name.value),
        &run.targets,
        &run.job_concurrency_limits,
        (limits, "dagnet_project.toml"),
    )
    .map_err(|e| error(run.name.position, e.message, e.help))?;
    Ok(
        resolve_job_concurrency_limits(&run.job_concurrency_limits, limits, target)
            .map(|(job_concurrency_limit, amount, limit)| {
                (
                    job_concurrency_limit.to_owned(),
                    BTreeMap::from([("amount".to_owned(), amount), ("limit".to_owned(), limit)]),
                )
            })
            .collect(),
    )
}
