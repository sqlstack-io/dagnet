//! Planner identity data.

use std::collections::HashMap;

/// A graph node identity: resource type (or fingerprint node type) and name, ordered as Python's `(resource_type, name)`.
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct GraphKey {
    pub kind: String,
    pub name: String,
}

impl From<&(String, String)> for GraphKey {
    fn from((kind, name): &(String, String)) -> Self {
        Self {
            kind: kind.clone(),
            name: name.clone(),
        }
    }
}

/// One node of an identity graph: its upstream keys in order and its local hash.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct IdentityNode {
    pub upstream_keys: Vec<GraphKey>,
    pub local_hash: Option<String>,
}

/// An identity graph: nodes by key and the order nodes are resolved in.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct IdentityGraph {
    pub nodes: HashMap<GraphKey, IdentityNode>,
    pub execution_order: Vec<GraphKey>,
}
