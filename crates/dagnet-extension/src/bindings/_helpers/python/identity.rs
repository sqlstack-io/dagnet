//! Identify imported Python files and resolve asset versions over the dependency graph.

use std::collections::{HashMap, HashSet};
use std::path::PathBuf;

use dagnet_discovery::module_imports::main::imported_files::imported_files;
use dagnet_planner::planner_identity::main::expected_graph_identity_hashes::expected_graph_identity_hashes;
use dagnet_planner::planner_identity::main::graph_write_identity_hashes::graph_write_identity_hashes;
use dagnet_planner::planner_identity::models::{GraphKey, IdentityGraph, IdentityNode};
use pyo3::prelude::{Python, pyfunction};

/// The enclosing package inits, then the files `source`'s imports run from `search_roots`, once each.
#[pyfunction]
#[pyo3(signature = (*, path, source, search_roots))]
pub(crate) fn python_imported_files(
    py: Python<'_>,
    path: PathBuf,
    source: &str,
    search_roots: Vec<PathBuf>,
) -> Vec<PathBuf> {
    let version = py.version_info();
    py.detach(|| imported_files(&path, source, &search_roots, (version.major, version.minor)))
}

type AssetHashes = HashMap<String, String>;

/// Resolve the expected graph and the selected outputs using recorded outside inputs.
#[pyfunction]
pub(crate) fn asset_version_hashes(
    py: Python<'_>,
    nodes: Vec<(String, Vec<String>, String)>,
    selected: Vec<String>,
    recorded: AssetHashes,
) -> (AssetHashes, AssetHashes) {
    py.detach(|| {
        let key = |name: String| GraphKey {
            kind: "asset".into(),
            name,
        };
        let mut graph = IdentityGraph::default();
        for (name, parents, local) in nodes {
            let asset = key(name);
            graph.execution_order.push(asset.clone());
            graph.nodes.insert(
                asset,
                IdentityNode {
                    upstream_keys: parents.into_iter().map(key).collect(),
                    local_hash: Some(local),
                },
            );
        }
        let expected: AssetHashes = expected_graph_identity_hashes(&graph)
            .into_iter()
            .filter_map(|(node, hash)| Some((node.name, hash?)))
            .collect();
        let selection: HashSet<GraphKey> = selected.into_iter().map(key).collect();
        let base: Vec<(GraphKey, String)> = recorded
            .into_iter()
            .map(|(name, hash)| (key(name), hash))
            .collect();
        let written: AssetHashes = graph_write_identity_hashes(&graph, &selection, base)
            .into_iter()
            .map(|(node, hash)| (node.name, hash))
            .collect();
        (expected, written)
    })
}
