//! Fixed wording of the access domain.

/// Why the standalone server refuses a trigger change: it reads triggers but cannot change them yet.
pub(crate) const TRIGGER_CHANGES_UNAVAILABLE: &str = "dgn server cannot change triggers yet";
/// Why the standalone server refuses an ad-hoc run: it runs only published jobs.
pub(crate) const RUN_CHANGES_UNAVAILABLE: &str = "dgn server runs only published jobs; publish the job and run it with 'dgn build --select job:NAME'";
