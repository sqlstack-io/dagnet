//! One selector token, parsed or refused with its S-code.

use crate::selector::_helpers::parse::parse;
use crate::selector::constants::SELECTOR_KINDS;
use crate::selector::errors::SelectorError;
use crate::selector::models::ParsedSelector;

/// Python's `parse_selector` for one token, such as `+tag:finance`, `models/staging` or `a~b+`.
pub fn parse_selector(raw: &str) -> Result<ParsedSelector, SelectorError> {
    parse(raw, &SELECTOR_KINDS)
}
