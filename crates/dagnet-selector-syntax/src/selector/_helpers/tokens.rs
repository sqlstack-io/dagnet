//! A selection's tokens and comma parts, each parsed against a product's kinds.

use crate::selector::_helpers::parse::parse;
use crate::selector::constants::INTERSECTION_SEPARATOR;
use crate::selector::main::token_spans::token_spans;
use crate::selector::models::{SelectionPart, SelectionToken};

/// `text`'s whitespace-separated tokens and their comma parts, each parsed with `kinds` as the kinds before `:`.
pub(crate) fn tokens(text: &str, kinds: &[&str]) -> Vec<SelectionToken> {
    token_spans(text)
        .into_iter()
        .map(|(start, end, _)| token(text, (start, end), kinds))
        .collect()
}

fn token(text: &str, (start, end): (usize, usize), kinds: &[&str]) -> SelectionToken {
    let mut parts: Vec<SelectionPart> = Vec::new();
    let mut from: usize = start;
    for raw in text[start..end].split(INTERSECTION_SEPARATOR) {
        parts.push(SelectionPart {
            start: from,
            end: from + raw.len(),
            parsed: parse(raw, kinds),
        });
        from += raw.len() + INTERSECTION_SEPARATOR.len_utf8();
    }
    SelectionToken { start, end, parts }
}
