//! Common scalar settings on a project, target or execution section.
use crate::rules::models::Problem;
use dagnet_cursor::algebra::main::parse_duration::parse_duration;
use dagnet_discovery::models::ConfigValue;

pub fn check_settings(value: &ConfigValue, label: &str) -> Result<(), Problem> {
    if let Some(n) = value.get("concurrency")
        && !matches!(n, ConfigValue::Integer(1..))
    {
        return Err(Problem::plain(format!("{label}.concurrency must be >= 1"))
            .at(format!("{label}.concurrency")));
    }
    if let Some(grace) = value.get("cancel_grace")
        && !matches!(grace,ConfigValue::String(s) if parse_duration(s).and_then(|d|d.fixed_seconds()).is_some())
    {
        return Err(Problem::plain(format!(
            "{label}.cancel_grace must be a positive fixed duration such as '60s' or '5m'"
        ))
        .at(format!("{label}.cancel_grace")));
    }
    Ok(())
}
