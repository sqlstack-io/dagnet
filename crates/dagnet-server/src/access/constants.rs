//! Fixed wording of the access domain.

/// Why the standalone server refuses a trigger change: it reads triggers but cannot change them yet.
pub(crate) const TRIGGER_CHANGES_UNAVAILABLE: &str = "dgn server cannot change triggers yet";
