//! Keep job exclusions from reappearing as implicit checks when combining selections.

use crate::plan::_helpers::selection::{Graph, Rows, index};
use crate::plan::models::JobNodes;
use dagnet_discovery::graph::main::downstream_edges::downstream_edges;
use std::collections::{HashMap, HashSet};

/// Return the ordered selection and its exclusions. A named check can still override a job's exclusion.
pub fn asset_selection(
    parents: Rows,
    tags: HashMap<String, Vec<String>>,
    (checks, jobs, suppressed): (HashSet<String>, &JobNodes, &HashSet<String>),
    (select, exclude, checks_only): (&str, &str, bool),
) -> Result<(Vec<String>, HashSet<String>), String> {
    let downstream = downstream_edges(&parents);
    let graph = Graph {
        up: index(&parents),
        down: index(&downstream),
        tags,
        checks,
        jobs,
        checks_only,
    };
    let (selected, excluded) = graph.selected(&parents, (select, exclude), suppressed)?;
    let order = if checks_only {
        let mut order: Vec<_> = selected.into_iter().collect();
        order.sort();
        order
    } else {
        graph.ordered(&parents, &downstream, &selected)?
    };
    Ok((order, excluded))
}
