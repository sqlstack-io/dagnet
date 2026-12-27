//! Python's `str.splitlines()` with no arguments.

use crate::text::constants::LINE_BOUNDARIES;

/// Python's `text.splitlines()`: lines without their endings; `\r\n` ends one line.
#[must_use]
pub fn python_splitlines(text: &str) -> Vec<&str> {
    let mut lines: Vec<&str> = Vec::new();
    let mut start: usize = 0;
    let mut characters = text.char_indices().peekable();
    while let Some((index, character)) = characters.next() {
        if !LINE_BOUNDARIES.contains(&character) {
            continue;
        }
        lines.push(&text[start..index]);
        start = index + character.len_utf8();
        if character == '\r' && characters.peek().is_some_and(|(_, next)| *next == '\n') {
            let _ = characters.next();
            start += 1;
        }
    }
    if start < text.len() {
        lines.push(&text[start..]);
    }
    lines
}
