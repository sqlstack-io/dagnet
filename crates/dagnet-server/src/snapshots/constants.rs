//! Bounds of the snapshot reads.

/// Snapshots whose documents one statement reads.
pub(crate) const SNAPSHOTS_PER_STATEMENT: usize = 100;
