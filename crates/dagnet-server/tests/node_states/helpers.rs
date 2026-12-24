//! Test support for a host's node-state tests: how many snapshot catalogs, node-list bodies and states bodies the cache built, so a test can prove each is built once per publication or version however many people read it.

use std::sync::atomic::{AtomicUsize, Ordering};

/// The index in [`BODIES`] of a snapshot catalog built.
pub const CATALOG: usize = 0;
/// The index in [`BODIES`] of a node-list body serialized.
pub const NODE_LIST: usize = 1;
/// The index in [`BODIES`] of a states body serialized.
pub const STATES: usize = 2;

/// Catalogs, node-list bodies and states bodies built since the last [`take_bodies`], in that order, across every cache in the process.
pub static BODIES: [AtomicUsize; 3] = [const { AtomicUsize::new(0) }; 3];

/// Count one build of `kind`.
pub fn count_body(kind: usize) {
    BODIES[kind].fetch_add(1, Ordering::SeqCst);
}

/// The bodies built since the last call, which starts the next count.
pub fn take_bodies() -> [usize; 3] {
    BODIES
        .each_ref()
        .map(|count| count.swap(0, Ordering::SeqCst))
}
