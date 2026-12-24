//! Names the declaration reads compare against.

/// The job setting naming how many nodes a run builds at once.
pub(crate) const CONCURRENCY_SETTING: &str = "concurrency";

/// A job setting that lets its runs go on past failing audits.
pub(crate) const IGNORE_AUDIT_FAILURES_SETTING: &str = "ignore_audit_failures";

/// The snapshot document listing the providers a location declares.
pub(crate) const PROVIDERS_DOCUMENT: &str = "providers";

/// How many due times a person's trigger listing gives for each running schedule.
pub(crate) const UPCOMING_TIMES: usize = 5;

/// The only group-wide `wait_for` a job group accepts: each member waits for the jobs it reads from.
pub(crate) const WAIT_FOR_JOBS: &str = "job";
