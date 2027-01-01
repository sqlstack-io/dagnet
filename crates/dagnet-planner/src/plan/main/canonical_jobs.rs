use dagnet_selector_syntax::selector::constants::{JOB_GROUP_KIND, JOB_KIND, NAME_KIND};
use dagnet_selector_syntax::selector::main::selection_tokens::selection_tokens;
use dagnet_selector_syntax::selector::models::ParsedSelector;

/// Bare job names take precedence over assets. Preserve explicit kinds and graph operators.
pub fn canonical_jobs(
    text: &str,
    job: impl Fn(&str) -> bool,
    group: impl Fn(&str) -> bool,
) -> String {
    let mut canonical = text.to_owned();
    for part in selection_tokens(text)
        .into_iter()
        .flat_map(|token| token.parts)
        .rev()
    {
        if let Ok(ParsedSelector::Kind {
            kind,
            value,
            upstream,
            ..
        }) = part.parsed
            && kind == NAME_KIND
        {
            let prefix = if job(&value) {
                JOB_KIND
            } else if group(&value) {
                JOB_GROUP_KIND
            } else {
                continue;
            };
            canonical.insert_str(part.start + usize::from(upstream), &format!("{prefix}:"));
        }
    }
    canonical
}
