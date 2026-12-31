use crate::planner_identity::main::expected_graph_identity_hashes::expected_graph_identity_hashes;
use crate::planner_identity::main::graph_write_identity_hashes::graph_write_identity_hashes;
use crate::planner_identity::models::GraphKey;
use crate::planner_identity::tests::helpers::{
    chain_head_hash, chain_identity_graph, cyclic_identity_graph, identity_graph,
    ladder_identity_graph, model,
};
use crate::planner_identity::tests::test_types::{
    DeepChainTestCase, IdentityGraphSizeTestCase, IdentityGraphTestCase,
};
use crate::planner_identity::types::IdentityHashes;
use std::collections::HashSet;
#[test]
fn given_identity_graph_when_resolving_then_matches_pinned_python_hashes() {
    let pinned = |hash: &str| hash.to_owned();
    let test_cases = [
        IdentityGraphTestCase {
            description: "acyclic graph with an unknown upstream and a node without a local hash",
            graph: identity_graph(),
            selected: HashSet::from([model("b"), model("c")]),
            base_hashes: vec![(model("a"), "base_a".to_owned())],
            expected_hashes: vec![
                (
                    model("a"),
                    Some(pinned(
                        "b737ca7ee563ae80e457bb3d1dfe64edd2b4c015a8f88b6f87d5c113b68897fd",
                    )),
                ),
                (
                    model("b"),
                    Some(pinned(
                        "b1d269f24b600f5b30f9b68dc34f0305ebf3c23b3657ebb147b6cae7ffaf8282",
                    )),
                ),
                (model("x"), None),
                (
                    model("c"),
                    Some(pinned(
                        "3f7d5648557bef56e83e9b9b9cc1789cf758e32310f142d733b3d57a5caabc15",
                    )),
                ),
                (model("d"), None),
            ],
            expected_write_hashes: vec![
                (model("a"), pinned("base_a")),
                (
                    model("b"),
                    pinned("1780fb66cc0e91d38e4be3c63ffa49e52abaa5365a68aad535ff04218f58ecc9"),
                ),
                (
                    model("c"),
                    pinned("d41afd29f6fdfaa9bc2a55fd9e5f1a75b2e8dbe100f431706a67938e21fd1b86"),
                ),
            ],
        },
        IdentityGraphTestCase {
            description: "cycle broken with the local hash of the node being resolved",
            graph: cyclic_identity_graph(),
            selected: HashSet::from([model("a"), model("b")]),
            base_hashes: Vec::new(),
            expected_hashes: vec![
                (
                    model("a"),
                    Some(pinned(
                        "9c389106b00932fd7ff1b7dd3778747eac217990a9a73b16c80a9f0bbbf9f527",
                    )),
                ),
                (
                    model("b"),
                    Some(pinned(
                        "b8c36ab63f3421b0ce0f3b1b55428334e42f1c1a8db65d10707bdc236a81da76",
                    )),
                ),
            ],
            expected_write_hashes: vec![
                (
                    model("b"),
                    pinned("b8c36ab63f3421b0ce0f3b1b55428334e42f1c1a8db65d10707bdc236a81da76"),
                ),
                (
                    model("a"),
                    pinned("9c389106b00932fd7ff1b7dd3778747eac217990a9a73b16c80a9f0bbbf9f527"),
                ),
            ],
        },
    ];
    for test_case in test_cases {
        assert_eq!(
            (
                expected_graph_identity_hashes(&test_case.graph),
                graph_write_identity_hashes(
                    &test_case.graph,
                    &test_case.selected,
                    test_case.base_hashes
                ),
            ),
            (test_case.expected_hashes, test_case.expected_write_hashes),
            "{}",
            test_case.description
        );
    }
}

#[test]
fn given_dense_ladder_when_resolving_write_hashes_then_resolves_each_node_once() {
    let test_cases = [IdentityGraphSizeTestCase {
        description: "four hundred fully selected layers",
        layer_count: 400,
        expected_hash_count: 800,
    }];
    for test_case in test_cases {
        let graph = ladder_identity_graph(test_case.layer_count);
        let selected: HashSet<GraphKey> = graph.nodes.keys().cloned().collect();
        assert_eq!(
            graph_write_identity_hashes(&graph, &selected, Vec::new()).len(),
            test_case.expected_hash_count,
            "{}",
            test_case.description
        );
    }
}

#[test]
fn given_deep_chain_when_walking_graph_then_does_not_overflow_the_stack() {
    let test_cases = [DeepChainTestCase {
        description: "one hundred thousand chained models",
        depth: 100_000,
        expected_hash_count: 100_000,
    }];
    for test_case in test_cases {
        let graph = chain_identity_graph(test_case.depth);
        let head: GraphKey = model(&format!("m{}", test_case.depth - 1));
        let expected: IdentityHashes = expected_graph_identity_hashes(&graph);
        assert_eq!(
            expected.len(),
            test_case.expected_hash_count,
            "{}",
            test_case.description
        );
        assert_eq!(
            expected.last().map(|(_, hash)| hash.clone()),
            Some(chain_head_hash(test_case.depth)),
            "{}",
            test_case.description
        );
        let selected: HashSet<GraphKey> = graph.nodes.keys().cloned().collect();
        let written: Vec<(GraphKey, String)> =
            graph_write_identity_hashes(&graph, &selected, Vec::new());
        assert_eq!(
            written.len(),
            test_case.expected_hash_count,
            "{}",
            test_case.description
        );
        assert_eq!(
            written
                .iter()
                .find(|(key, _)| *key == head)
                .map(|(_, hash)| hash.clone()),
            chain_head_hash(test_case.depth),
            "{}",
            test_case.description
        );
    }
}
