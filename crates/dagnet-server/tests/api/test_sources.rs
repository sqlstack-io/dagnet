//! A compiled graph's sources become one document per file, however many nodes a file declares.
use crate::api::_helpers::transport::publications::source_documents;
use crate::api::tests::{
    helpers::{SOURCE_ASSETS, many_in_one_file},
    test_types::SourcesTestCase,
};
use serde_json::json;

#[test]
fn given_compiled_sources_when_publishing_then_each_file_is_stored_once_and_lines_outside_it_are_refused()
 {
    let test_cases = [
        SourcesTestCase {
            description: "one file declaring every asset",
            sources: Some,
            expected_kinds: &["source_lines", "source:python/nodes/many.py"],
            expected_last_lines: Some(
                json!({"path": "python/nodes/many.py", "line": 5998, "end_line": 6000}),
            ),
            expected_error: None,
        },
        SourcesTestCase {
            description: "a graph from a compile that sends no sources",
            sources: |_| None,
            expected_kinds: &[],
            expected_last_lines: None,
            expected_error: None,
        },
        SourcesTestCase {
            description: "lines past the end of their file",
            sources: |mut sources| {
                sources["nodes"]["asset:a0"]["end_line"] = json!(6001);
                Some(sources)
            },
            expected_kinds: &[],
            expected_last_lines: None,
            expected_error: Some("asset:a0's lines 1-6001 fall outside python/nodes/many.py"),
        },
        SourcesTestCase {
            description: "a node the snapshot lacks",
            sources: |mut sources| {
                sources["nodes"]["asset:gone"] =
                    json!({"path": "python/nodes/many.py", "line": 1, "end_line": 1});
                Some(sources)
            },
            expected_kinds: &[],
            expected_last_lines: None,
            expected_error: Some("names unknown node asset:gone"),
        },
    ];
    let (nodes, sources, size) = many_in_one_file();
    for test_case in test_cases {
        let result = source_documents((test_case.sources)(sources.clone()), &nodes);
        let error: String = result
            .as_ref()
            .err()
            .map(ToString::to_string)
            .unwrap_or_default();
        let documents = result.unwrap_or_default();
        assert_eq!(
            error.is_empty(),
            test_case.expected_error.is_none(),
            "{}: {error}",
            test_case.description
        );
        assert!(
            error.contains(test_case.expected_error.unwrap_or_default()),
            "{}: {error}",
            test_case.description
        );
        let kinds: Vec<&str> = documents.iter().map(|(kind, _)| kind.as_str()).collect();
        assert_eq!(kinds, test_case.expected_kinds, "{}", test_case.description);
        // The file's text once, not once per asset: a copy per asset would be 2,000 times its size.
        let stored: usize = documents.iter().map(|(_, body)| body.len()).sum();
        assert!(
            stored < size + SOURCE_ASSETS * 80,
            "{}: stored {stored} bytes for a {size}-byte file",
            test_case.description
        );
        let last = documents.first().map(|(_, body)| {
            serde_json::from_slice::<serde_json::Value>(body).expect("lines")["source_lines"]
                [format!("asset:a{}", SOURCE_ASSETS - 1)]
            .clone()
        });
        assert_eq!(
            last, test_case.expected_last_lines,
            "{}",
            test_case.description
        );
    }
}
