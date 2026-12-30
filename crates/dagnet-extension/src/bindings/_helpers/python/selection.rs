//! Resolve parsed selector parts against a discovered asset graph.

use dagnet_core::text::main::glob_match::glob_match;
use dagnet_planner::plan::main::asset_order::asset_order as order;
use dagnet_planner::plan::models::JobNodes;
use dagnet_selector_syntax::selector::constants::{JOB_GROUP_KIND, JOB_KIND, NAME_KIND};
use dagnet_selector_syntax::selector::main::selection_tokens::selection_tokens;
use dagnet_selector_syntax::selector::models::ParsedSelector;
use pyo3::exceptions::PyValueError;
use pyo3::prelude::{PyResult, pyfunction};
use std::collections::{BTreeSet, HashMap, HashSet};

type Groups = HashMap<String, Vec<String>>;
type Jobs = HashMap<String, (String, String)>;

/// Resolve the jobs whose settings apply before importing any project code.
#[pyfunction]
pub(crate) fn named_jobs(
    text: &str,
    jobs: HashSet<String>,
    groups: Groups,
) -> PyResult<(String, BTreeSet<String>)> {
    let mut named: BTreeSet<String> = BTreeSet::new();
    let mut canonical = text.to_owned();
    for part in selection_tokens(text)
        .into_iter()
        .flat_map(|token| token.parts)
        .rev()
    {
        let Ok(ParsedSelector::Kind {
            kind,
            value,
            upstream,
            ..
        }) = part.parsed
        else {
            continue;
        };
        let prefix = match kind.as_str() {
            NAME_KIND if jobs.contains(&value) => JOB_KIND,
            NAME_KIND if groups.contains_key(&value) => JOB_GROUP_KIND,
            JOB_KIND | JOB_GROUP_KIND => &kind,
            _ => continue,
        };
        if kind == NAME_KIND {
            canonical.insert_str(part.start + usize::from(upstream), &format!("{prefix}:"));
        }
        let matches: Vec<String> = if prefix == JOB_KIND {
            jobs.iter()
                .filter(|name| glob_match(name, &value))
                .cloned()
                .collect()
        } else {
            groups
                .iter()
                .filter(|(name, _)| glob_match(name, &value))
                .flat_map(|(_, members)| members.iter().cloned())
                .collect()
        };
        if matches.is_empty() {
            return Err(PyValueError::new_err(format!(
                "error[S007] Unknown {prefix}: {value}"
            )));
        }
        named.extend(matches);
    }
    Ok((canonical, named))
}

/// Resolve exclusions within each job before combining its nodes with other selectors.
#[pyfunction]
pub(crate) fn asset_order(
    parents: Vec<(String, Vec<String>)>,
    tags: HashMap<String, Vec<String>>,
    inputs: (HashSet<String>, Jobs, Groups),
    selectors: (&str, &str, bool),
) -> PyResult<Vec<String>> {
    let (checks, jobs, groups) = inputs;
    let mut nodes = JobNodes::default();
    for (name, (select, exclude)) in jobs {
        let selected = order(
            parents.clone(),
            tags.clone(),
            (checks.clone(), &JobNodes::default()),
            (&select, &exclude, false),
        )
        .map_err(PyValueError::new_err)?;
        nodes.jobs.insert(name, selected.into_iter().collect());
    }
    for (group, members) in groups {
        let selected: HashSet<String> = members
            .iter()
            .filter_map(|member| nodes.jobs.get(member))
            .flatten()
            .cloned()
            .collect();
        nodes.job_groups.insert(group, selected);
    }
    order(parents, tags, (checks, &nodes), selectors).map_err(PyValueError::new_err)
}
