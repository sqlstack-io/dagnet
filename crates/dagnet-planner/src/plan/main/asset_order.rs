//! Resolve selector text against an asset graph: each asset's parents, every node's tags, and which nodes are checks.

use crate::plan::_helpers::selection::Rows;
use crate::plan::models::JobNodes;
use std::collections::{HashMap, HashSet};

/// The selected assets and checks in build order: `select` (or everything) less `exclude`, with each check whose inputs all stay selected; with `checks_only`, only checks, sorted. `jobs` holds each job's and job group's nodes, which `job:` and `job_group:` select; a caller that resolves them itself passes none.
pub fn asset_order(
    parents: Rows,
    tags: HashMap<String, Vec<String>>,
    inputs: (HashSet<String>, &JobNodes),
    selectors: (&str, &str, bool),
) -> Result<Vec<String>, String> {
    crate::plan::main::asset_selection::asset_selection(
        parents,
        tags,
        (inputs.0, inputs.1, &HashSet::new()),
        selectors,
    )
    .map(|(order, _)| order)
}
