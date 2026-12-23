use std::collections::BTreeSet;

use crate::scheduler::_helpers::asset::manual::narrow;
use crate::scheduler::models::AssetNode;
use crate::scheduler::tests::test_types::ManualNarrowingTestCase;

#[test]
fn given_selectors_on_a_manual_run_when_the_server_narrows_the_job_then_it_keeps_what_dgn_build_would_build()
 {
    let node = |key: &str, depends_on: &[&str], tags: &[&str]| AssetNode {
        key: key.into(),
        check: key.starts_with("check:"),
        depends_on: depends_on.iter().map(|key| (*key).to_owned()).collect(),
        tags: tags.iter().map(|tag| (*tag).to_owned()).collect(),
    };
    let nodes = [
        node("asset:raw", &[], &["daily"]),
        node("asset:orders", &["asset:raw"], &[]),
        node("check:counted", &["asset:orders"], &[]),
        node("asset:other", &[], &["daily"]),
    ];
    let job: BTreeSet<String> = ["asset:raw", "asset:orders", "check:counted"]
        .into_iter()
        .map(str::to_owned)
        .collect();
    let test_cases = [
        ManualNarrowingTestCase {
            description: "an asset with its upstream keeps the check that reads it",
            select: "+asset:orders",
            exclude: "",
            expected: Ok(vec!["asset:orders", "asset:raw", "check:counted"]),
        },
        ManualNarrowingTestCase {
            description: "an asset without its upstream asset is refused as dgn build refuses it",
            select: "asset:orders",
            exclude: "",
            expected: Err("Include upstream raw with +orders"),
        },
        ManualNarrowingTestCase {
            description: "leaving out an asset a check reads is refused as dgn build refuses it",
            select: "",
            exclude: "asset:orders",
            expected: Err("Include upstream orders with +counted"),
        },
        ManualNarrowingTestCase {
            description: "a tag reaching outside the job keeps only the job's nodes",
            select: "tag:daily",
            exclude: "",
            expected: Ok(vec!["asset:raw"]),
        },
        ManualNarrowingTestCase {
            description: "selectors that match only nodes outside the job leave nothing to run",
            select: "asset:other",
            exclude: "",
            expected: Err("the selectors leave nothing of the job to run"),
        },
        ManualNarrowingTestCase {
            description: "an unknown name is refused before anything is chosen",
            select: "asset:missing",
            exclude: "",
            expected: Err("Unknown asset selector: asset:missing"),
        },
    ];
    for test_case in test_cases {
        let narrowed = narrow(&nodes, &job, (test_case.select, test_case.exclude));
        let expected = test_case
            .expected
            .map(|keys| keys.into_iter().map(str::to_owned).collect::<BTreeSet<_>>())
            .map_err(str::to_owned);
        assert_eq!(narrowed, expected, "{}", test_case.description);
    }
}
