//! Which nodes custom-role grants cover.

use std::collections::BTreeSet;

use serde_json::Value;

use crate::access::main::decisions::decode_grants::decode_grants;
use crate::access::models::PermissionScope;
use crate::access::types::{AccessAction, GrantResolver};
use dagnet_store::store::types::Row;

/// Nodes on which these effective grants allow the action; a grant that resolved to none gives nothing.
pub(crate) fn granted_nodes<A: AccessAction>(
    value: &Value,
    action: A,
    resolve: Option<GrantResolver<'_>>,
) -> BTreeSet<String> {
    let mut nodes: BTreeSet<String> = BTreeSet::new();
    for grant in decode_grants::<A>(value).unwrap_or_default() {
        if !grant.permissions.contains(&action) {
            continue;
        }
        for selector in &grant.nodes {
            if let Some(resolve) = resolve {
                nodes.extend(resolve(selector));
            } else if let Some(keys) = grant.resolved_nodes.get(selector) {
                nodes.extend(keys.iter().cloned());
            }
        }
    }
    nodes
}

/// Custom roles whose effective grants add coverage, and requested nodes none covers; built-ins have no grants.
pub(crate) fn custom_coverage<A: AccessAction>(
    rows: &[&Row],
    scope: &PermissionScope<A>,
    resolve: Option<GrantResolver<'_>>,
) -> (Vec<String>, Vec<String>) {
    let mut covered: BTreeSet<String> = BTreeSet::new();
    let mut granting: Vec<String> = Vec::new();
    for row in rows {
        let role_key = row["role_key"].as_str().unwrap_or_default();
        let nodes = granted_nodes(&row["resolved_grants_json"], scope.action, resolve);
        let adds = if scope.nodes.is_empty() {
            !nodes.is_empty() && granting.is_empty()
        } else {
            scope
                .nodes
                .iter()
                .any(|node| nodes.contains(node) && !covered.contains(node))
        };
        if !adds {
            continue;
        }
        if !granting.iter().any(|key| key == role_key) {
            granting.push(role_key.into());
        }
        covered.extend(nodes.into_iter().filter(|node| scope.nodes.contains(node)));
    }
    let missing: Vec<String> = scope.nodes.difference(&covered).cloned().collect();
    (granting, missing)
}
