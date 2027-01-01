use crate::inventory::_helpers::{
    overrides::{merge, patch_for},
    placement::sharing_problem,
};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};

/// Start with selected assets only. A null entry is an asset with no request.
pub fn resolve_resource_overrides<'a>(
    mut assets: BTreeMap<String, Value>,
    profiles: &BTreeMap<String, Value>,
    values: impl IntoIterator<Item = (&'a str, Option<&'a BTreeSet<String>>)>,
    mut scope: impl FnMut(&str) -> Result<BTreeSet<String>, String>,
) -> Result<BTreeMap<String, Value>, String> {
    let mut changes: BTreeMap<String, Value> = BTreeMap::new();
    for (value, member) in values {
        let (text, selected) = match value.split_once('@') {
            Some((_, selector)) if selector.trim().is_empty() || selector.contains('@') => {
                return Err(format!("Expected one selector after @ in {value:?}"));
            }
            Some((text, selector)) => (text.trim(), Some(scope(selector.trim())?)),
            None => (value.trim(), None),
        };
        let patch = patch_for(text, profiles)?;
        let mut matched = false;
        let mut applied = false;
        for (key, request) in &mut assets {
            if member.is_some_and(|keys| !keys.contains(key))
                || selected.as_ref().is_some_and(|keys| !keys.contains(key))
            {
                continue;
            }
            matched = true;
            let change = changes.entry(key.clone()).or_insert_with(
                || json!({"before":request,"after":request,"applied":[],"skipped":[]}),
            );
            let (field, reason) = match merge(request, &patch) {
                Ok(updated) => {
                    applied = true;
                    *request = updated;
                    change["after"] = request.clone();
                    (
                        "applied",
                        "asset requests the required resources".to_owned(),
                    )
                }
                Err(reason) => ("skipped", reason),
            };
            if let Some(entries) = change[field].as_array_mut() {
                entries.push(json!({"value":value,"reason":reason}));
            }
        }
        if !matched {
            return Err(format!(
                "Resource override {value:?} matches no selected asset"
            ));
        }
        if !applied {
            return Err(format!(
                "Resource override {value:?} applies to no selected asset"
            ));
        }
    }
    for (key, change) in &changes {
        if change["before"] != change["after"]
            && let Some(problem) = sharing_problem(&change["after"])
        {
            return Err(format!("{key}: {problem}"));
        }
    }
    Ok(changes)
}
