use crate::argv::models::Run;

impl Run<'_> {
    /// The corrected command for a selection verb with only bare words left over.
    pub fn selection_error(
        &self,
        program: &str,
        argv: &[String],
        unknown: &[String],
    ) -> Option<String> {
        if unknown.is_empty() || unknown.iter().any(|word| word.starts_with('-')) {
            return None;
        }
        let start: usize = argv.len().checked_sub(self.command_tail)?;
        let mut words: Vec<&str> = vec![program];
        words.extend(argv[..start].iter().map(String::as_str));
        words.push("--select");
        words.extend(unknown.iter().map(String::as_str));
        let mut bare = self.bare_offsets.iter().copied().peekable();
        for (i, word) in argv[start..].iter().enumerate() {
            if bare.next_if_eq(&(self.command_tail - i)).is_none() {
                words.push(word);
            }
        }
        Some(words.into_iter().map(quote).collect::<Vec<_>>().join(" "))
    }
}

fn quote(word: &str) -> String {
    if !word.is_empty()
        && word
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"_@%+=:,./-".contains(&b))
    {
        word.to_owned()
    } else {
        format!("'{}'", word.replace('\'', "'\\''"))
    }
}
