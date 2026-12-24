//! The snapshot documents that keep discovered sets, and the item that stands for a set never discovered.

/// The snapshot document that keeps every discovered set.
pub const DISCOVERED_DOCUMENT: &str = "discovered";
/// The snapshot document that names, for each discovered set, the `for_each` assets that read it.
pub const DISCOVERED_ASSETS_DOCUMENT: &str = "discovered_assets";
/// What stands for the item ID in the one node of a set that was never discovered.
pub const PLACEHOLDER_ITEM: &str = "*";
