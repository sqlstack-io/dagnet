//! A selection as the web UI reads it.

use crate::selector::_helpers::json::token_json;
use crate::selector::_helpers::tokens::tokens;

/// `text`'s tokens, parsed with `kinds` as the kinds before `:`, as JSON with offsets in JavaScript's UTF-16 units.
pub fn selection_json(text: &str, kinds: &[&str]) -> String {
    let tokens: Vec<String> = tokens(text, kinds)
        .iter()
        .map(|token| token_json(text, token))
        .collect();
    format!("[{}]", tokens.join(","))
}
