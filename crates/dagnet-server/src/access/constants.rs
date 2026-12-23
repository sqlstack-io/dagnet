//! Fixed wording of the access domain.

/// Why the standalone server refuses a trigger change: it reads triggers but cannot change them yet.
pub(crate) const TRIGGER_CHANGES_UNAVAILABLE: &str = "dgn server cannot change triggers yet";
/// Why the standalone server refuses a change to a run: the asset scheduler starts, cancels and retries its runs itself.
pub(crate) const RUN_CHANGES_UNAVAILABLE: &str = "dgn server cannot change runs yet";
