use crate::rules::constants::{LISTED_SUPPORTED_KEYS_LIMIT, SUGGESTION_CUTOFF};
use dagnet_core::text::main::close_matches::close_matches;
/// Suggest corrections for unknown keys in a host's configuration.
#[must_use]
pub fn unsupported_keys_help(keys: &[&str], supported: &[&str]) -> String {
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
