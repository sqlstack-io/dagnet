use crate::planner_identity::models::{GraphKey, IdentityGraph};
use crate::planner_identity::types::IdentityHashes;
use std::collections::HashSet;
pub(super) struct IdentityGraphTestCase {
    pub(super) description: &'static str,
    pub(super) graph: IdentityGraph,
    pub(super) selected: HashSet<GraphKey>,
    pub(super) base_hashes: Vec<(GraphKey, String)>,
    pub(super) expected_hashes: IdentityHashes,
    pub(super) expected_write_hashes: Vec<(GraphKey, String)>,
}

pub(super) struct IdentityGraphSizeTestCase {
    pub(super) description: &'static str,
    pub(super) layer_count: usize,
    pub(super) expected_hash_count: usize,
}

pub(super) struct DeepChainTestCase {
    pub(super) description: &'static str,
    pub(super) depth: usize,
    pub(super) expected_hash_count: usize,
}
