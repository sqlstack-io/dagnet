//! Every variable layer supports the same value types, including nested entries.
use crate::rules::models::Problem;
use dagnet_discovery::models::ConfigValue;

pub fn undated(name: &str, value: &ConfigValue) -> Result<(), Problem> {
    match value {
        ConfigValue::Date(_) | ConfigValue::DateTime(_) | ConfigValue::Time(_) =>
            Err(Problem::plain(format!("variable '{name}' can't be a date or time; write it as text, such as \"2026-12-14\"")).at(format!("vars.{name}"))),
        ConfigValue::List(items) => items.iter().try_for_each(|item|undated(name,item)),
        ConfigValue::Map(entries) => entries.iter().try_for_each(|(_,item)|undated(name,item)),
        _ => Ok(()),
    }
}
