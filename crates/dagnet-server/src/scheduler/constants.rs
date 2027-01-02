//! How the scheduler cycle retries, backs off, prunes ticks and words a skipped trigger.

pub(crate) const OUTPUT_RETRIES: u64 = 3;
pub(crate) const RECORD_RESULT: &str = "record";
pub(crate) const RESULT_CANDIDATES: &str = "candidates";
pub(crate) const RESULT_PARENTS: &str = "parents";
pub(crate) const EXPAND_ITEMS: &str = "expand_items";
pub(crate) const CLAIM_ITEM: &str = "claim_item";
pub(crate) const ITEM_CANDIDATES: &str = "item_candidates";
pub(crate) const RECORD_ITEM: &str = "record_item";
pub(crate) const ITEM_INDEX: &str = "item_index";
pub(crate) const GROUP_INPUTS: &str = "group_inputs";
pub(crate) const RESULT_HASH_LEN: usize = 64;
pub(crate) const RUNTIME_PART_LIMIT: usize = 64;
pub(crate) const HISTORY_FIELDS: usize = 4;
pub(crate) const PAYLOAD_READ: &str = "payload";
pub(crate) const RESULT_LINE_LIMIT: usize = 128 * 1024;
pub(crate) const RESULT_MESSAGE_LIMIT: usize = 16 * 1024 * 1024;
pub(crate) const CPU: &str = "cpu";
pub(crate) const GPU: &str = "gpu";
pub(crate) const MEMORY_LIMIT_EXCEEDED: &str = "memory_limit_exceeded";
/// The same step fenced this many times in a row fails the Scheduler row of server health and backs off.
pub(crate) const REPEATED_FENCES: u32 = 3;
/// Covered and skipped ticks older than this are deleted.
pub(crate) const TICK_RETENTION_DAYS: i64 = 30;
pub(crate) const TICK_RETENTION_BATCH: usize = 100;
/// Batches per cleanup pass; a longer backlog resumes next cycle, after the lease renews.
pub(crate) const TICK_RETENTION_BATCHES_PER_PASS: usize = 10;
pub(crate) const TICK_RETENTION_INTERVAL_SECONDS: u64 = 60;
/// How long scheduler cycles may stop at the control database's statement limit in a row before health says the scheduler is failing; any cycle that completes starts it again.
pub(crate) const TIMED_OUT_FAILING_AFTER: std::time::Duration = std::time::Duration::from_secs(600);
/// The longest wait between retries while the sandbox worker keeps failing: one lease renewal interval, so the scheduler keeps its lease through a long outage.
pub(crate) const SANDBOX_WORKER_RETRY_CEILING: std::time::Duration =
    std::time::Duration::from_secs(dagnet_control::scheduler::constants::RENEW_INTERVAL_SECONDS);
/// How many times the sandbox worker retry wait doubles from one second before the ceiling caps it.
pub(crate) const SANDBOX_WORKER_BACKOFF_DOUBLINGS: u32 = 3;
/// Stop renewing after two lease periods without a scheduler step completing.
pub(crate) const STEP_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(60);
/// Stalls inside this window count toward `MAX_RESTARTS`.
pub(crate) const RESTART_WINDOW: std::time::Duration = std::time::Duration::from_secs(600);
/// Stalls within `RESTART_WINDOW` after which the scheduler fails health instead of restarting again.
pub(crate) const MAX_RESTARTS: usize = 3;
/// Who asks for the runs the scheduler queues.
pub(crate) const SCHEDULER_ACTOR: &str = "system:scheduler";
/// Names the audit event of a manual job request, derived from its run ID.
pub(crate) const MANUAL_JOB_AUDIT_TAG: &[u8] = b"manual-job-request";
/// Names the audit event of a manual job request that joined a waiting run, derived from its run ID.
pub(crate) const JOINED_JOB_AUDIT_TAG: &[u8] = b"manual-job-joined";
/// The node kind of a check in a snapshot's nodes.
pub(crate) const CHECK_KIND: &str = "check";
pub(crate) const ASSET_KIND: &str = "asset";
/// The prefix of a signed-in person's actor, before their principal ID.
pub(crate) const PRINCIPAL_ACTOR: &str = "principal:";

/// The snapshot document holding an asset project's published manifest.
pub(crate) const MANIFEST_DOCUMENT: &str = "manifest";
/// The snapshot document holding its jobs and compiled job groups.
pub(crate) const DEFINITIONS_DOCUMENT: &str = "definitions";

/// Why `dgn server` refuses to publish a target again: no location worker claims the work.
pub(crate) const REPUBLISH_UNAVAILABLE: &str =
    "dgn server has no location worker to publish again; publish with dgn publish";
