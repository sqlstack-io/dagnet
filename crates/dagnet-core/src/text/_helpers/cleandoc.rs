//! Line helpers behind the `inspect.cleandoc` port.

/// `line[count:]` in code points.
pub(crate) fn skip_chars(line: &str, count: usize) -> &str {
    line.char_indices()
        .nth(count)
        .map_or("", |(index, _)| &line[index..])
}
