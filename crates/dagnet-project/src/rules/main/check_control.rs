//! Endpoints apply to the project. Only consent to plain HTTP is target-specific.
use crate::rules::constants::{
    CONTROL_KEYS, MAX_PLAN_SLOTS, SYNC_INTERVAL_HELP, SYNC_RETRY_HELP, TARGET_CONTROL_KEYS,
};
use crate::rules::main::{check_keys::check_keys, mapping::mapping};
use crate::rules::models::Problem;
use dagnet_cursor::algebra::main::parse_duration::parse_duration;
use dagnet_discovery::models::ConfigValue;

pub fn check_control(value: &ConfigValue, target: Option<&str>) -> Result<(), Problem> {
    if let Some(name) = target {
        let label = format!("targets.{name}.control");
        check_keys(mapping(Some(value), &label)?, TARGET_CONTROL_KEYS, &label)?;
        if let Some(consent) = value.get("allow_http_login")
            && !matches!(consent, ConfigValue::Bool(_))
        {
            return Err(
                Problem::plain(format!("{label}.allow_http_login must be true or false"))
                    .at(format!("{label}.allow_http_login")),
            );
        }
        return Ok(());
    }
    check_keys(mapping(Some(value), "control")?, CONTROL_KEYS, "control")?;
    for (key, help) in [
        (
            "server",
            "a server origin such as 'https://control.example.com'",
        ),
        ("location", "a non-empty location name"),
    ] {
        if let Some(item) = value.get(key)
            && !matches!(item,ConfigValue::String(s) if !s.trim().is_empty())
        {
            return Err(Problem::plain(format!("control.{key} must be {help}"))
                .at(format!("control.{key}")));
        }
    }
    for (key, minimum, help) in [
        ("sync_at_least_every", 60, SYNC_INTERVAL_HELP),
        ("sync_retry_after", 1, SYNC_RETRY_HELP),
    ] {
        if let Some(item) = value.get(key) {
            let valid = matches!(item,ConfigValue::String(s) if (key=="sync_at_least_every" && matches!(s.as_str(),"0"|"0s"|"off")) || parse_duration(s).and_then(|d|d.fixed_seconds()).is_some_and(|n|n>=minimum));
            if !valid {
                return Err(
                    Problem::plain(format!("control.{key} {help}")).at(format!("control.{key}"))
                );
            }
        }
    }
    if let Some(slots) = value.get("plan_slots")
        && !matches!(slots, ConfigValue::Integer(1..=MAX_PLAN_SLOTS))
    {
        return Err(Problem::plain(format!(
            "control.plan_slots must be a whole number from 1 to {MAX_PLAN_SLOTS}"
        ))
        .at("control.plan_slots"));
    }
    Ok(())
}
