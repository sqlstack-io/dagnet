use crate::plan::tests::test_types::Upstream;
use dagnet_discovery::graph::models::Graph;

/// The graph of `upstream` rows.
pub(crate) fn graph(upstream: Upstream) -> Graph {
    Graph::from_upstream(upstream.iter().map(|nodes| nodes.to_vec()).collect())
}

/// 0 and 3 are roots; 1 reads 3, 2 reads 0, 4 reads 2 and 1, 5 stands alone.
pub(crate) const PROJECT: Upstream = &[&[], &[3], &[0], &[], &[2, 1], &[]];

/// An asset graph as the resolver takes it: each node's parents, every node's tags, and the checks.
pub(crate) type AssetGraph = (
    Vec<(String, Vec<String>)>,
    std::collections::HashMap<String, Vec<String>>,
    std::collections::HashSet<String>,
);

/// `orders -> returns -> report`, a check on each of the first two, and `report` tagged daily.
pub(crate) fn asset_graph() -> AssetGraph {
    let parents = [
        ("orders", &[][..]),
        ("returns", &["orders"][..]),
        ("report", &["returns"][..]),
        ("counted", &["orders"][..]),
        ("returns_ok", &["returns"][..]),
    ]
    .map(|(name, inputs)| {
        (
            name.to_owned(),
            inputs.iter().map(|i| (*i).to_owned()).collect(),
        )
    })
    .to_vec();
    let tags = [
        ("orders", vec![]),
        ("returns", vec![]),
        ("report", vec!["daily".to_owned()]),
        ("counted", vec![]),
        ("returns_ok", vec![]),
    ]
    .map(|(name, tags)| (name.to_owned(), tags))
    .into();
    (
        parents,
        tags,
        std::collections::HashSet::from(["counted".to_owned(), "returns_ok".to_owned()]),
    )
}
