use std::collections::{HashMap, HashSet};

use crate::plan::main::asset_order::asset_order;
use crate::plan::models::JobNodes;
use crate::plan::tests::helpers::asset_graph;
use crate::plan::tests::test_types::AssetOrderTestCase;

#[test]
fn given_an_asset_graph_when_resolving_selectors_then_checks_follow_their_inputs_in_build_order() {
    let test_cases = [
        AssetOrderTestCase {
            description: "a node and its downstream bring every check whose inputs stay selected",
            select: "orders+",
            exclude: "",
            expected_order: Ok(&["orders", "returns", "report", "counted", "returns_ok"]),
        },
        AssetOrderTestCase {
            description: "an exclusion leaves the rest of the downstream",
            select: "orders+",
            exclude: "report",
            expected_order: Ok(&["orders", "returns", "counted", "returns_ok"]),
        },
        AssetOrderTestCase {
            description: "a check whose input is not selected stays out",
            select: "returns",
            exclude: "",
            expected_order: Ok(&["returns", "returns_ok"]),
        },
        AssetOrderTestCase {
            description: "an excluded check stays out though its inputs are selected",
            select: "returns",
            exclude: "returns_ok",
            expected_order: Ok(&["returns"]),
        },
        AssetOrderTestCase {
            description: "a tag selects only the tagged node",
            select: "tag:daily",
            exclude: "",
            expected_order: Ok(&["report"]),
        },
        AssetOrderTestCase {
            description: "a node kind selects every node of it, here each check whose inputs the selection then holds",
            select: "kind:check",
            exclude: "",
            expected_order: Ok(&["counted", "returns_ok"]),
        },
        AssetOrderTestCase {
            description: "a node kind narrows a job to its assets, and the checks on them come along",
            select: "job:returns_job,kind:asset",
            exclude: "",
            expected_order: Ok(&["returns", "report", "returns_ok"]),
        },
        AssetOrderTestCase {
            description: "a job glob selects what every matching job selects",
            select: "job:*_job",
            exclude: "kind:check",
            expected_order: Ok(&["orders", "returns", "report"]),
        },
        AssetOrderTestCase {
            description: "a job group selects what its member jobs select, with the checks that follow",
            select: "job_group:nightly_group",
            exclude: "",
            expected_order: Ok(&["orders", "returns", "counted", "returns_ok"]),
        },
        AssetOrderTestCase {
            description: "a job group is not a job",
            select: "job:nightly_group",
            exclude: "",
            expected_order: Err("Unknown asset selector: job:nightly_group"),
        },
        AssetOrderTestCase {
            description: "an unknown job is refused",
            select: "job:missing",
            exclude: "",
            expected_order: Err("Unknown asset selector: job:missing"),
        },
        AssetOrderTestCase {
            description: "an unknown name is refused",
            select: "missing",
            exclude: "",
            expected_order: Err("Unknown asset selector: missing"),
        },
    ];
    for test_case in test_cases {
        let (parents, tags, checks) = asset_graph();
        let inputs: HashMap<String, Vec<String>> = parents.iter().cloned().collect();
        let sets = |rows: &[(&str, &[&str])]| -> HashMap<String, HashSet<String>> {
            rows.iter()
                .map(|(name, nodes)| {
                    (
                        (*name).to_owned(),
                        nodes.iter().map(|n| (*n).to_owned()).collect(),
                    )
                })
                .collect()
        };
        let jobs = JobNodes {
            jobs: sets(&[
                ("orders_job", &["orders", "counted"]),
                ("returns_job", &["returns", "report", "returns_ok"]),
            ]),
            job_groups: sets(&[("nightly_group", &["orders", "counted", "returns"])]),
        };
        let result = asset_order(
            parents,
            tags,
            (checks, &jobs),
            (test_case.select, test_case.exclude, false),
        );
        let got = result
            .as_ref()
            .map(|order| order.iter().map(String::as_str).collect::<HashSet<&str>>())
            .map_err(String::as_str);
        assert_eq!(
            got,
            test_case
                .expected_order
                .map(|nodes| nodes.iter().copied().collect::<HashSet<&str>>()),
            "{}",
            test_case.description
        );
        let order = result.unwrap_or_default();
        for (position, node) in order.iter().enumerate() {
            let earlier = &order[..position];
            assert!(
                inputs[node]
                    .iter()
                    .all(|input| !order.contains(input) || earlier.contains(input)),
                "{}: {node} before its inputs in {order:?}",
                test_case.description
            );
        }
    }
}
