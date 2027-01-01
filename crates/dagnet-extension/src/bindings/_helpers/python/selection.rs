//! Resolve parsed selector parts against a discovered asset graph.

use dagnet_core::text::main::glob_match::glob_match;
use dagnet_planner::plan::main::asset_selection::asset_selection;
use dagnet_planner::plan::models::JobNodes;
use dagnet_project::orchestration_files::main::resolve_retry::resolve_retry;
use dagnet_selector_syntax::selector::constants::{JOB_GROUP_KIND, JOB_KIND, NAME_KIND};
use dagnet_selector_syntax::selector::main::selection_tokens::selection_tokens;
use dagnet_selector_syntax::selector::models::ParsedSelector;
use pyo3::exceptions::PyValueError;
use pyo3::prelude::{Bound, PyAny, PyAnyMethods, PyResult, pyfunction};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

type Groups = HashMap<String, Vec<String>>;
type Jobs = HashMap<String, (String, String, bool)>;
type Retries = BTreeMap<String, (u8, u32)>;
type SelectionInputs = (HashSet<String>, (Jobs, Groups, Retries), HashSet<String>);

#[pyfunction]
pub(crate) fn resource_overrides(
    data: &str,
    values: Vec<(String, Option<BTreeSet<String>>)>,
    scope: &Bound<'_, PyAny>,
) -> PyResult<String> {
    let (assets, profiles) =
        serde_json::from_str(data).map_err(|e| PyValueError::new_err(format!("{e}")))?;
    let changes =
        dagnet_control::inventory::main::resolve_resource_overrides::resolve_resource_overrides(
            assets,
            &profiles,
            values.iter().map(|(v, keys)| (v.as_str(), keys.as_ref())),
            |selector| {
                scope
                    .call1((selector,))
                    .and_then(|result| result.extract::<Vec<String>>())
                    .map(|names| names.into_iter().collect())
                    .map_err(|e| e.to_string())
            },
        )
        .map_err(PyValueError::new_err)?;
    Ok(serde_json::json!(changes).to_string())
}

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
    inputs: SelectionInputs,
    selectors: (&str, &str, bool),
) -> PyResult<(Vec<String>, Retries)> {
    let (checks, (jobs, groups, defaults), explicit) = inputs;
    let mut nodes = JobNodes::default();
    let mut suppressed: HashSet<String> = HashSet::new();
    for (name, (select, exclude, included)) in jobs {
        let (selected, excluded) = asset_selection(
            parents.clone(),
            tags.clone(),
            (checks.clone(), &JobNodes::default(), &HashSet::new()),
            (&select, &exclude, false),
        )
        .map_err(PyValueError::new_err)?;
        if included {
            suppressed.extend(excluded);
        }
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
    let (selected, _) = asset_selection(parents, tags, (checks, &nodes, &suppressed), selectors)
        .map_err(PyValueError::new_err)?;
    let mut retries = Retries::new();
    for key in &selected {
        let jobs = defaults
            .iter()
            .filter(|(name, _)| nodes.jobs.get(*name).is_some_and(|keys| keys.contains(key)))
            .map(|(name, value)| (name.as_str(), Some(*value)));
        match resolve_retry(explicit.contains(key).then_some(None), jobs, true) {
            Ok(Some((_, Some(value)))) => {
                retries.insert(key.clone(), value);
            }
            Ok(_) => {}
            Err(conflicts) => {
                let ((first, _), (second, _)) = conflicts[0];
                return Err(PyValueError::new_err(format!(
                    "{key}: jobs {first} and {second} set different retries; use --no-job-settings"
                )));
            }
        }
    }
    Ok((selected, retries))
}
