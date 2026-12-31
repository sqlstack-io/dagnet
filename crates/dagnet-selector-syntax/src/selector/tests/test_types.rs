use crate::selector::models::ParsedSelector;

pub(super) struct CorpusTestCase {
    pub(super) description: &'static str,
    pub(super) inputs: &'static [&'static str],
    pub(super) expected_corpus: String,
}

pub(super) struct ProductKindsTestCase {
    pub(super) description: &'static str,
    pub(super) kinds: &'static [&'static str],
    pub(super) input: &'static str,
    pub(super) expected_parts: Vec<Result<ParsedSelector, &'static str>>,
}
