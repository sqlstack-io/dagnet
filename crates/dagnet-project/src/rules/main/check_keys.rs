//! Check mapping keys, keeping the hosts' project and declaration diagnostics distinct.
use crate::rules::main::unsupported_keys_help::unsupported_keys_help;
use crate::rules::models::Problem;
use dagnet_discovery::models::ConfigValue;
pub fn check_keys(
    mapping: &[(ConfigValue, ConfigValue)],
    allowed: &[&str],
    label: &str,
) -> Result<(), Problem> {
    let mut unknown: Vec<&str> = mapping
        .iter()
        .map(|(key, _)| match key {
            ConfigValue::String(text) => text.as_str(),
            _ => "",
        })
        .filter(|name| !allowed.contains(name))
        .collect();
    if unknown.is_empty() {
        return Ok(());
    }
    unknown.sort_unstable();
    unknown.dedup();
    let mut listed = allowed.to_vec();
    listed.sort_unstable();
    listed.dedup();
    Err(Problem {
        rule: crate::rules::models::Rule::UnknownKey,
        path: format!("{label}.{}", unknown[0]),
        allowed: listed.iter().map(|key| (*key).to_owned()).collect(),
        message: format!(
            "{label} contains unknown key(s): {}. Allowed keys: {}",
            unknown.join(", "),
            listed.join(", ")
        ),
        help: Some(unsupported_keys_help(&unknown, allowed)),
    })
}
