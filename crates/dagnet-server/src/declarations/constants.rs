//! Names the declaration reads compare against.

/// The job setting naming how many nodes a run builds at once.
pub(crate) const CONCURRENCY_SETTING: &str = "concurrency";

/// A job setting that lets its runs go on past failing audits.
pub(crate) const IGNORE_AUDIT_FAILURES_SETTING: &str = "ignore_audit_failures";

/// The snapshot document listing the providers a location declares.
pub(crate) const PROVIDERS_DOCUMENT: &str = "providers";

/// The snapshot document holding each job's, group's and trigger's source as written.
pub(crate) const DECLARATIONS_DOCUMENT: &str = "declarations";

/// How many due times a person's trigger listing gives for each running schedule.
pub(crate) const UPCOMING_TIMES: usize = 5;

/// The only group-wide `wait_for` a job group accepts: each member waits for the jobs it reads from.
pub(crate) const WAIT_FOR_JOBS: &str = "job";

/// The snapshot document naming each node's file and lines, which `source:<path>` documents hold once per file.
pub(crate) const SOURCE_LINES_DOCUMENT: &str = "source_lines";

/// The prefix of the snapshot documents holding one source file's text each, by its path in the project.
pub(crate) const SOURCE_DOCUMENT_PREFIX: &str = "source:";

/// What a compiled graph carries its sources under: each file's text once, and each node's file and lines.
pub(crate) const COMPILED_SOURCES: &str = "sources";
