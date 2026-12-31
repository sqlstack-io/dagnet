use crate::selector::_helpers::tokens::tokens;
use crate::selector::models::SelectionToken;

/// `text`'s tokens and comma parts, each parsed with a product's own `kinds` as the kinds a part may name before `:`.
pub fn selection_tokens_with_kinds(text: &str, kinds: &[&str]) -> Vec<SelectionToken> {
    tokens(text, kinds)
}
