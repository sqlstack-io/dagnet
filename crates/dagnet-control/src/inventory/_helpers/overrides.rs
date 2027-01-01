//! One value is atomic: a mixed device and memory request cannot partially apply.

use crate::inventory::_helpers::placement::{bytes, micros};
use crate::inventory::constants::{CPU, EXTRA, GPU};
use serde_json::{Value, json};

pub(crate) fn patch_for(
    text: &str,
    profiles: &std::collections::BTreeMap<String, Value>,
) -> Result<Value, String> {
    if !text.contains('=') {
        return profiles
            .get(text)
            .cloned()
            .ok_or_else(|| format!("Unknown resource profile {text:?}"));
    }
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
