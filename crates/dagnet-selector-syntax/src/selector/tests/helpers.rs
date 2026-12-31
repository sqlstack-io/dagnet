use crate::selector::_helpers::json::quoted;
use crate::selector::constants::SELECTOR_KINDS;
use crate::selector::main::selection_json::selection_json;
use crate::selector::models::ParsedSelector;

/// The UI fixture the corpus is checked against.
const COMMITTED_CORPUS: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../ui/packages/dagnet-ui/src/selection/selector-corpus.json"
);
/// Where the corpus this parser reads is written, for the host UI build to copy into the UI.
const WRITTEN_CORPUS: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../target/selector-corpus.json"
);

/// The corpus for `inputs`, one case per line as the UI fixture holds it, also written to `target/`.
pub(super) fn written_corpus(inputs: &[&str]) -> String {
    let cases: Vec<String> = inputs
        .iter()
        .map(|input| {
            format!(
                "{{\"input\":{},\"tokens\":{}}}",
                quoted(input),
                selection_json(input, &SELECTOR_KINDS)
            )
        })
        .collect();
    let corpus: String = format!("[\n{}\n]\n", cases.join(",\n"));
    let target: &std::path::Path = std::path::Path::new(WRITTEN_CORPUS);
    std::fs::create_dir_all(target.parent().expect("the corpus has a folder"))
        .expect("target/ is writable");
    std::fs::write(target, &corpus).expect("target/ is writable");
    corpus
}

/// The corpus committed for the UI's unit test, empty until the host UI build first writes it.
pub(super) fn committed_corpus() -> String {
    std::fs::read_to_string(COMMITTED_CORPUS).unwrap_or_default()
}

/// A parsed `kind:value` part, with its `+` markers as (upstream, downstream).
pub(super) fn kind(
    kind: &str,
    value: &str,
    (upstream, downstream): (bool, bool),
) -> ParsedSelector {
    ParsedSelector::Kind {
        kind: kind.to_owned(),
        value: value.to_owned(),
        upstream,
        downstream,
    }
}
