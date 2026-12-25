//! Resolve selector text against an asset graph: each asset's parents, every node's tags, and which nodes are checks.

use crate::plan::_helpers::selection::{Graph, Rows, index};
use crate::plan::models::JobNodes;
use dagnet_discovery::graph::main::downstream_edges::downstream_edges;
use std::collections::{HashMap, HashSet};

/// The selected assets and checks in build order: `select` (or everything) less `exclude`, with each check whose inputs all stay selected; with `checks_only`, only checks, sorted. `jobs` holds each job's and job group's nodes, which `job:` and `job_group:` select; a caller that resolves them itself passes none.
pub fn asset_order(
    parents: Rows,
    tags: HashMap<String, Vec<String>>,
    (checks, jobs): (HashSet<String>, &JobNodes),
    selectors: (&str, &str, bool),
) -> Result<Vec<String>, String> {
    let (select, exclude, checks_only) = selectors;
    let downstream = downstream_edges(&parents);
    let graph = Graph {
        up: index(&parents),
        down: index(&downstream),
        tags,
        checks,
        jobs,
        checks_only,
    };
    let selected = graph.selected(&parents, select, exclude)?;
    if checks_only {
        let mut order: Vec<_> = selected.into_iter().collect();
        order.sort();
        return Ok(order);
    }
    graph.ordered(&parents, &downstream, &selected)
}
