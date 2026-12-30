//! Check mapping keys, keeping the hosts' project and declaration diagnostics distinct.
use crate::rules::constants::{LISTED_SUPPORTED_KEYS_LIMIT, SUGGESTION_CUTOFF};
use crate::rules::models::Problem;
use dagnet_core::text::main::close_matches::close_matches;
use dagnet_discovery::models::ConfigValue;

#[must_use]
fn unsupported_keys_help(keys: &[&str], supported: &[&str]) -> String {
    let mut candidates = supported.to_vec();
    candidates.sort_unstable();
    candidates.dedup();
    let suggestions: Vec<String> = keys
        .iter()
        .filter_map(|key| {
            let nearest = close_matches(key, &candidates, 1, SUGGESTION_CUTOFF)
                .into_iter()
                .next()?;
            Some(if keys.len() == 1 {
                format!("'{nearest}'")
            } else {
                format!("'{nearest}' for '{key}'")
            })
        })
        .collect();
    if !suggestions.is_empty() {
        return format!("did you mean {}?", suggestions.join(", "));
    }
    if candidates.len() <= LISTED_SUPPORTED_KEYS_LIMIT {
        return format!("supported keys: {}", candidates.join(", "));
    }
    "remove the key; see the reference for supported keys".to_owned()
}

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
