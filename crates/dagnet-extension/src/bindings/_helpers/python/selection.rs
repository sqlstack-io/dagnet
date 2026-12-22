//! Resolve parsed selector parts against a discovered asset graph.

use dagnet_core::text::main::glob_match::glob_match;
use dagnet_discovery::graph::main::{downstream_edges::downstream_edges, kahn_order::kahn_order};
use dagnet_planner::plan::main::selector_closure::selector_closure;
use dagnet_selector_syntax::selector::constants::{NAME_KIND, TAG_KIND};
use dagnet_selector_syntax::selector::main::selection_tokens::selection_tokens;
use dagnet_selector_syntax::selector::models::ParsedSelector;
use pyo3::exceptions::PyValueError;
use pyo3::prelude::{PyResult, pyfunction};
use std::collections::{HashMap, HashSet, VecDeque};

const ASSET: &str = "asset";
const CHECK: &str = "check";
type Rows = Vec<(String, Vec<String>)>;

#[pyfunction]
pub(crate) fn asset_order(
    parents: Rows,
    tags: HashMap<String, Vec<String>>,
    checks: HashSet<String>,
    selectors: (&str, &str, bool),
) -> PyResult<Vec<String>> {
    let (select, exclude, checks_only) = selectors;
    let downstream = downstream_edges(&parents);
    let graph = Graph {
        up: index(&parents),
        down: index(&downstream),
        tags,
        checks,
        checks_only,
    };
    let mut selected = if checks_only && select.is_empty() {
        graph.checks.clone()
    } else if select.is_empty() {
        graph.tags.keys().cloned().collect()
    } else {
        graph.matches(select)?
    };
    let excluded = graph.matches(exclude)?;
    for key in &excluded {
        selected.remove(key);
    }
    if checks_only {
        let mut order: Vec<_> = selected.into_iter().collect();
        order.sort();
        return Ok(order);
    }
    for (name, inputs) in &parents {
        if graph.checks.contains(name)
            && !excluded.contains(name)
            && inputs.iter().all(|key| selected.contains(key))
        {
            selected.insert(name.clone());
        }
    }
    if selected.is_empty() {
        return Err(PyValueError::new_err("Empty asset selection"));
    }
    let mut nodes: Vec<&String> = selected.iter().collect();
    nodes.sort();
    let mut counts: HashMap<&String, usize> = HashMap::new();
    for (key, inputs) in &parents {
        if selected.contains(key) {
            counts.insert(
                key,
                inputs
                    .iter()
                    .filter(|input| selected.contains(*input))
                    .count(),
            );
        }
    }
    let order = kahn_order((nodes, counts), VecDeque::new(), |name| {
        downstream[graph.down.positions[*name]].1.iter()
    });
    if order.len() != selected.len() {
        return Err(PyValueError::new_err("Asset dependency cycle"));
    }
    Ok(order.into_iter().cloned().collect())
}

struct Direction<'a> {
    rows: &'a Rows,
    positions: HashMap<String, usize>,
}

fn index(rows: &Rows) -> Direction<'_> {
    Direction {
        rows,
        positions: rows
            .iter()
            .enumerate()
            .map(|(i, (name, _))| (name.clone(), i))
            .collect(),
    }
}

impl Direction<'_> {
    fn reach(&self, roots: &HashSet<String>) -> HashSet<String> {
        selector_closure(roots, self.rows, &self.positions)
            .into_iter()
            .cloned()
            .collect()
    }
}

struct Graph<'a> {
    up: Direction<'a>,
    down: Direction<'a>,
    tags: HashMap<String, Vec<String>>,
    checks: HashSet<String>,
    checks_only: bool,
}

impl Graph<'_> {
    fn matches(&self, text: &str) -> PyResult<HashSet<String>> {
        let mut union: HashSet<String> = HashSet::new();
        for token in selection_tokens(text) {
            let mut intersection: Option<HashSet<String>> = None;
            for part in token.parts {
                let selector = part.parsed.map_err(|e| PyValueError::new_err(e.message))?;
                if self.checks_only
                    && !matches!(
                        &selector,
                        ParsedSelector::Kind {
                            upstream: false,
                            downstream: false,
                            ..
                        }
                    )
                {
                    return Err(PyValueError::new_err(
                        "C681: graph operators cannot select checks",
                    ));
                }
                let (roots, up, down) = match selector {
                    ParsedSelector::Kind {
                        kind,
                        value,
                        upstream,
                        downstream,
                    } => {
                        let roots: HashSet<String> = self
                            .tags
                            .iter()
                            .filter(|(name, _)| !self.checks_only || self.checks.contains(*name))
                            .filter(|(name, tags)| match kind.as_str() {
                                NAME_KIND => glob_match(name, &value),
                                ASSET | CHECK => {
                                    self.checks.contains(*name) == (kind == CHECK)
                                        && glob_match(name, &value)
                                }
                                TAG_KIND => tags.contains(&value),
                                _ => false,
                            })
                            .map(|(name, _)| name.clone())
                            .collect();
                        (roots, upstream, downstream)
                    }
                    ParsedSelector::Path {
                        start,
                        end,
                        upstream,
                        downstream,
                    } => {
                        let mut from = self.down.reach(&HashSet::from([start.clone()]));
                        let mut to = self.up.reach(&HashSet::from([end.clone()]));
                        from.insert(start);
                        to.insert(end);
                        from.retain(|name| to.contains(name) && self.tags.contains_key(name));
                        (from, upstream, downstream)
                    }
                };
                if roots.is_empty() {
                    return Err(PyValueError::new_err(format!(
                        "Unknown {} selector: {}",
                        if self.checks_only { CHECK } else { ASSET },
                        &text[part.start..part.end]
                    )));
                }
                let mut expanded = roots.clone();
                if up {
                    expanded.extend(self.up.reach(&roots));
                }
                if down {
                    expanded.extend(self.down.reach(&roots));
                }
                if let Some(existing) = &mut intersection {
                    existing.retain(|key| expanded.contains(key));
                } else {
                    intersection = Some(expanded);
                }
            }
            union.extend(intersection.unwrap_or_default());
        }
        Ok(union)
    }
}
