use crate::selector::_helpers::tokens::tokens;
use crate::selector::constants::SELECTOR_KINDS;
use crate::selector::models::SelectionToken;

/// `text`'s whitespace-separated tokens and their comma parts, each parsed, as a `-s` selection reads them.
pub fn selection_tokens(text: &str) -> Vec<SelectionToken> {
    tokens(text, &SELECTOR_KINDS)
}
