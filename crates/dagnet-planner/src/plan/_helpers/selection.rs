//! The asset graph a selection resolves over, indexed both ways.

use crate::plan::main::selector_closure::selector_closure;
use crate::plan::models::JobNodes;
use dagnet_core::text::main::glob_match::glob_match;
use dagnet_discovery::graph::main::kahn_order::kahn_order;
use dagnet_selector_syntax::selector::constants::{
    JOB_GROUP_KIND, JOB_KIND, NAME_KIND, NODE_KIND_KIND, TAG_KIND,
};
use dagnet_selector_syntax::selector::main::selection_tokens::selection_tokens;
use dagnet_selector_syntax::selector::models::ParsedSelector;
use std::collections::{HashMap, HashSet, VecDeque};

const ASSET: &str = "asset";
const CHECK: &str = "check";
pub(crate) type Rows = Vec<(String, Vec<String>)>;

pub(crate) struct Direction<'a> {
    rows: &'a Rows,
    pub(crate) positions: HashMap<String, usize>,
}

pub(crate) fn index(rows: &Rows) -> Direction<'_> {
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

pub(crate) struct Graph<'a> {
    pub(crate) up: Direction<'a>,
    pub(crate) down: Direction<'a>,
    pub(crate) tags: HashMap<String, Vec<String>>,
    pub(crate) checks: HashSet<String>,
    /// Each job's and job group's nodes, which `job:` and `job_group:` select.
    pub(crate) jobs: &'a JobNodes,
    pub(crate) checks_only: bool,
}

impl Graph<'_> {
    /// `select` (or every node) less `exclude`; outside `checks_only`, with each check whose inputs all stay selected.
    pub(crate) fn selected(
        &self,
        parents: &Rows,
        (select, exclude): (&str, &str),
        suppressed: &HashSet<String>,
    ) -> Result<(HashSet<String>, HashSet<String>), String> {
        let mut selected = if self.checks_only && select.is_empty() {
            self.checks.clone()
        } else if select.is_empty() {
            self.tags.keys().cloned().collect()
        } else {
            self.matches(select)?
        };
        let excluded = self.matches(exclude)?;
        for key in &excluded {
            selected.remove(key);
        }
        if self.checks_only {
            return Ok((selected, excluded));
        }
        for (name, inputs) in parents {
            if self.checks.contains(name)
                && !excluded.contains(name)
                && !suppressed.contains(name)
                && inputs.iter().all(|key| selected.contains(key))
            {
                selected.insert(name.clone());
            }
        }
        if selected.is_empty() {
            return Err("Empty asset selection".to_owned());
        }
        Ok((selected, excluded))
    }

    /// The node's kind, `asset` or `check`, which `kind:<glob>` matches.
    fn node_kind(&self, name: &str) -> &'static str {
        if self.checks.contains(name) {
            CHECK
        } else {
            ASSET
        }
    }

    /// Whether one of `sets` whose name matches `pattern` holds the node, as `job:<glob>` and `job_group:<glob>` select.
    fn in_set(sets: &HashMap<String, HashSet<String>>, name: &str, pattern: &str) -> bool {
        sets.iter()
            .any(|(job, nodes)| glob_match(job, pattern) && nodes.contains(name))
    }

    /// `selected` in build order, upstream first and by name among equals.
    pub(crate) fn ordered(
        &self,
        parents: &Rows,
        downstream: &Rows,
        selected: &HashSet<String>,
    ) -> Result<Vec<String>, String> {
        let mut nodes: Vec<&String> = selected.iter().collect();
        nodes.sort();
        let mut counts: HashMap<&String, usize> = HashMap::new();
        for (key, inputs) in parents {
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
            downstream[self.down.positions[*name]].1.iter()
        });
        if order.len() != selected.len() {
            return Err("Asset dependency cycle".to_owned());
        }
        Ok(order.into_iter().cloned().collect())
    }

    pub(crate) fn matches(&self, text: &str) -> Result<HashSet<String>, String> {
        let mut union: HashSet<String> = HashSet::new();
        for token in selection_tokens(text) {
            let mut intersection: Option<HashSet<String>> = None;
            for part in token.parts {
                let selector = part.parsed.map_err(|e| e.message)?;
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
                    return Err("C681: graph operators cannot select checks".to_owned());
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
                                NODE_KIND_KIND => glob_match(self.node_kind(name), &value),
                                JOB_KIND => Self::in_set(&self.jobs.jobs, name, &value),
                                JOB_GROUP_KIND => Self::in_set(&self.jobs.job_groups, name, &value),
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
                    return Err(format!(
                        "Unknown {} selector: {}",
                        if self.checks_only { CHECK } else { ASSET },
                        &text[part.start..part.end]
                    ));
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
