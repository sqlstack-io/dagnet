//! The cycle a planner can meet, the core plan Stage 1 returns, and the jobs asset selectors name.

use std::collections::{HashMap, HashSet};

/// The selected nodes depend on one another in a cycle.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Cycle {
    /// Selected nodes no wave could take, ascending.
    pub unscheduled: Vec<usize>,
}

/// What Stage 1 decides about a host's graph: the order its nodes run in and each node's readers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CorePlan<K> {
    /// Every node in dependency order, smallest ready node first.
    pub order: Vec<K>,
    /// Each node's readers, keyed in upstream-row order and then by dependencies never keyed, each list ascending.
    pub downstream: Vec<(K, Vec<K>)>,
}

/// Each job's and job group's nodes by bare name, by name: what `job:<glob>` and `job_group:<glob>` select.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct JobNodes {
    pub jobs: HashMap<String, HashSet<String>>,
    pub job_groups: HashMap<String, HashSet<String>>,
}
