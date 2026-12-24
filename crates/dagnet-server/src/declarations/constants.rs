//! Names the declaration reads compare against.

/// The job setting naming how many nodes a run builds at once.
pub(crate) const CONCURRENCY_SETTING: &str = "concurrency";

/// A job setting that lets its runs go on past failing audits.
pub(crate) const IGNORE_AUDIT_FAILURES_SETTING: &str = "ignore_audit_failures";

/// The snapshot document listing the providers a location declares.
pub(crate) const PROVIDERS_DOCUMENT: &str = "providers";
