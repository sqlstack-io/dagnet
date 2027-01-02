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
        cache: false,
        runtime_producer: None,
        resources: None,
        depends_on: depends_on.iter().map(|key| (*key).to_owned()).collect(),
        tags: tags.iter().map(|tag| (*tag).to_owned()).collect(),
        path: None,
        description: None,
        columns: Vec::new(),
        column_lineage: std::collections::BTreeMap::new(),
        definition_hash: String::new(),
        severity: None,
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
    let jobs = dagnet_planner::plan::models::JobNodes {
        jobs: std::collections::HashMap::from([(
            "nightly".to_owned(),
            ["raw", "orders", "counted"]
                .into_iter()
                .map(str::to_owned)
                .collect(),
        )]),
        job_groups: std::collections::HashMap::new(),
    };
    let test_cases = [
        ManualNarrowingTestCase {
            description: "a job selector intersected with a kind keeps that job's assets, with the checks they feed",
            select: "job:nightly,kind:asset",
            exclude: "",
            expected_selection: Ok(vec!["asset:orders", "asset:raw", "check:counted"]),
        },
        ManualNarrowingTestCase {
            description: "an asset with its upstream keeps the check that reads it",
            select: "+asset:orders",
            exclude: "",
            expected_selection: Ok(vec!["asset:orders", "asset:raw", "check:counted"]),
        },
        ManualNarrowingTestCase {
            description: "an asset without its upstream asset runs with its check, as dgn build runs it",
            select: "asset:orders",
            exclude: "",
            expected_selection: Ok(vec!["asset:orders", "check:counted"]),
        },
        ManualNarrowingTestCase {
            description: "leaving out an asset a check reads keeps the rest, as dgn build keeps it",
            select: "",
            exclude: "asset:orders",
            expected_selection: Ok(vec!["asset:raw", "check:counted"]),
        },
        ManualNarrowingTestCase {
            description: "a tag reaching outside the job keeps only the job's nodes",
            select: "tag:daily",
            exclude: "",
            expected_selection: Ok(vec!["asset:raw"]),
        },
        ManualNarrowingTestCase {
            description: "selectors that match only nodes outside the job leave nothing to run",
            select: "asset:other",
            exclude: "",
            expected_selection: Err("the selectors leave nothing of the job to run"),
        },
        ManualNarrowingTestCase {
            description: "an unknown name is refused before anything is chosen",
            select: "asset:missing",
            exclude: "",
            expected_selection: Err("Unknown asset selector: asset:missing"),
        },
    ];
    for test_case in test_cases {
        let narrowed = narrow((&nodes, &jobs), &job, (test_case.select, test_case.exclude));
        assert_eq!(
            narrowed,
            test_case
                .expected_selection
                .map(|keys| keys.into_iter().map(str::to_owned).collect::<BTreeSet<_>>())
                .map_err(str::to_owned),
            "{}",
            test_case.description
        );
    }
}
