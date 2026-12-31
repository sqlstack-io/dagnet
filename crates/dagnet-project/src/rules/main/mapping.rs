//! Require a table when the section is present.
use crate::rules::models::Problem;
use dagnet_discovery::models::ConfigValue;
pub fn mapping<'a>(
    value: Option<&'a ConfigValue>,
    label: &str,
) -> Result<&'a [(ConfigValue, ConfigValue)], Problem> {
    match value {
        None => Ok(&[]),
        Some(ConfigValue::Map(entries)) => Ok(entries),
        _ => Err(Problem::plain(format!("{label} must be a mapping")).at(label)),
    }
}
