//! One value is atomic: a mixed device and memory request cannot partially apply.

use crate::inventory::_helpers::placement::{bytes, micros, sharing_problem};
use crate::inventory::constants::{CPU, EXTRA, GPU};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};

/// Start with selected assets only. A null entry is an asset with no request.
pub(crate) fn resolve(
    mut assets: BTreeMap<String, Value>,
    profiles: &BTreeMap<String, Value>,
    values: &[String],
    mut scope: impl FnMut(&str) -> Result<BTreeSet<String>, String>,
) -> Result<BTreeMap<String, Value>, String> {
    let mut changes: BTreeMap<String, Value> = BTreeMap::new();
    for value in values {
        let (text, selected) = match value.split_once('@') {
            Some((_, selector)) if selector.trim().is_empty() || selector.contains('@') => {
                return Err(format!("Expected one selector after @ in {value:?}"));
            }
            Some((text, selector)) => (text.trim(), Some(scope(selector.trim())?)),
            None => (value.trim(), None),
        };
        let patch = if text.contains('=') {
            amounts(text)?
        } else {
            profiles
                .get(text)
                .cloned()
                .ok_or_else(|| format!("Unknown resource profile {text:?}"))?
        };
        let mut matched = false;
        let mut applied = false;
        for (key, request) in &mut assets {
            if selected.as_ref().is_some_and(|keys| !keys.contains(key)) {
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

pub(crate) fn amounts(text: &str) -> Result<Value, String> {
    let mut patch = json!({});
    for pair in text.split(',') {
        let invalid = || format!("Invalid resource amount {pair:?}");
        let (name, raw) = pair.split_once('=').ok_or_else(invalid)?;
        let (name, raw) = (name.trim(), raw.trim());
        let (slot, value) = match name {
            "memory" | "gpu_memory" => {
                let size = Value::from(raw);
                if !matches!(raw.as_bytes().first(), Some(b'1'..=b'9'))
                    || bytes(Some(&size)).is_none()
                {
                    return Err(invalid());
                }
                (&mut patch[name], size)
            }
            "cpu" | "gpu" => {
                let amount = raw.parse::<Value>().map_err(|_| invalid())?;
                if micros(&amount).is_none() || (name == CPU && !amount.is_u64()) {
                    return Err(invalid());
                }
                (&mut patch[name], amount)
            }
            _ => {
                let (kind, key) = name.split_once('.').ok_or_else(invalid)?;
                if kind == EXTRA
                    && device_name(key)
                    && !matches!(key, "cpu" | "gpu" | "memory" | "gpu_memory")
                {
                    let amount = raw.parse::<Value>().map_err(|_| invalid())?;
                    micros(&amount).ok_or_else(invalid)?;
                    (&mut patch["extra"][key], amount)
                } else if kind == GPU && !key.trim().is_empty() && !raw.is_empty() {
                    (&mut patch["selector"][name], json!([raw]))
                } else {
                    return Err(invalid());
                }
            }
        };
        if !slot.is_null() {
            return Err(format!("Repeated resource key {name:?}"));
        }
        *slot = value;
    }
    Ok(patch)
}

fn device_name(key: &str) -> bool {
    let mut chars = key.chars();
    chars
        .next()
        .is_some_and(|c| c.is_ascii_alphabetic() || c == '_')
        && chars.all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-'))
}

/// Return the first missing kind before changing any field of the request.
pub(crate) fn merge(request: &Value, patch: &Value) -> Result<Value, String> {
    if !request.is_object() {
        return Err("asset has no resources".into());
    }
    let extra = patch["extra"].as_object().into_iter().flatten();
    let selectors = patch["selector"].as_object().into_iter().flatten();
    let gpu = (patch.get("gpu").is_some() || patch.get("gpu_memory").is_some()).then_some("gpu");
    for kind in gpu.into_iter().chain(extra.map(|(k, _)| k.as_str())).chain(
        selectors
            .filter_map(|(key, _)| key.split_once('.'))
            .map(|pair| pair.0),
    ) {
        if !(kind == GPU && request.get(GPU).is_some()) && request[EXTRA].get(kind).is_none() {
            return Err(format!("asset does not request {kind}"));
        }
    }
    let mut request = request.clone();
    for (key, value) in patch.as_object().into_iter().flatten() {
        if let Some(fields) = value.as_object() {
            for (field, amount) in fields {
                request[key][field] = amount.clone();
            }
        } else {
            request[key] = value.clone();
        }
    }
    Ok(request)
}
