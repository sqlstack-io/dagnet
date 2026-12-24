/// The most node keys one statement lists.
pub const NODES_PER_STATEMENT: usize = 500;
/// On a run someone asked to cancel, naming who and why.
pub const CANCEL_REQUESTED_EVENT: &str = "run_cancel_requested";
/// A person forced a cancel already in progress.
pub const FORCE_CANCEL_REQUESTED_EVENT: &str = "run_force_cancel_requested";
/// A Python step whose cancel callbacks are running, with the grace its worker may take to stop it.
pub const NODE_STOPPING_EVENT: &str = "run_node_stopping";

/// The scheduler's event for a claimed run; a group member's also lists what it read without waiting for.
pub const RUN_CLAIMED_EVENT: &str = "run_claimed";
/// The event a claimed run records for the nodes it waits for, each with the run holding it.
pub const NODE_WAITS_EVENT: &str = "run_node_waits";
/// The key of a group member's `run_claimed` payload listing the upstream members it reads without waiting for.
pub const NOT_WAITED_FOR_KEY: &str = "not_waited_for";
/// The event a waiting run records when a release hands it nodes, with the run that released them.
pub const NODE_WAITS_CLEARED_EVENT: &str = "run_node_waits_cleared";

pub(crate) const FILE_SLOT_PREFIX: &str = "file:";
pub const HEARTBEAT_TIMEOUT_SECONDS: i64 = 45;
pub const MONITOR_BATCH_SIZE: usize = 100;
/// The most silent runs one control-store writer turn marks unresponsive; a monitor pass takes further turns up to `MONITOR_BATCH_SIZE`, so a backlog never holds the writer for a turn that grows with it.
pub const STALE_RUNS_PER_TURN: usize = 10;

/// The kinds of event queuing a run appends, in order; the last one's storage cursor is the run's.
pub(crate) const QUEUED_EVENT_KINDS: [&str; 2] = ["run_requested", "run_queued"];

pub(crate) const RERUN_AUDIT_TAG: &[u8] = b"rerun-request";

/// The UUID version of the run IDs the server derives from other IDs, which people may not supply.
pub(crate) const DERIVED_RUN_ID_VERSION: usize = 5;

pub const NODE_PENDING: &str = "pending";

pub const NODE_RUNNING: &str = "running";

pub const NODE_FAILED: &str = "failed";

/// The run node status `skipped:` selects.
pub const SKIPPED_RUN_NODE_STATUS: &str = "skipped";

/// The node states a rerun from failure, an automatic retry and a group treat as unfinished, as a SQL list.
pub const UNFINISHED_NODE_STATUSES: &str = "'failed','skipped','cancelled','not_run'";

/// Who requests a run's automatic `[retry]` follow-ups.
pub const RETRY_ACTOR: &str = "system:retry";

/// `[server] stale_claim_timeout` when unset: how long a lost run blocks the nodes it may still write.
pub const DEFAULT_STALE_CLAIM_TIMEOUT_SECONDS: i64 = 1_800;

/// The shortest `stale_claim_timeout`, past the worker's longest control grace and the launcher's kill window.
pub(crate) const MIN_STALE_CLAIM_TIMEOUT_SECONDS: i64 = 900;

/// How long after its warehouse deadline a lost run's statements are taken to have stopped.
pub(crate) const WAREHOUSE_DEADLINE_MARGIN_SECONDS: i64 = 300;

/// The event a run's end is recorded as, holding its outcome, reason and reason code.
pub const RUN_TERMINATED_EVENT: &str = "run_terminated";
/// The server signalled a run's worker to stop.
pub const WORKER_SIGNALLED_EVENT: &str = "run_worker_signalled";

/// The code a node fails with when its provider is missing secrets.
pub(crate) const MISSING_SECRET_ERROR_CODE: &str = "D012";
/// How a worker's message for such a node starts, and the phrase after its variables.
pub(crate) const MISSING_SECRET_PREFIX: &str = "provider ";
pub(crate) const MISSING_SECRET_PHRASE: &str = " not set (missing from ";

/// The code a node fails with when its worker stopped or vanished while building it; the worker's own execution codes are `R001` to `R012`, `R014` and `R015`.
pub(crate) const WORKER_LOST_ERROR_CODE: &str = "R013";
/// The code a cancelled Python step ends with when its cleanup failed or overran its grace, or its worker was lost while it ran: external work it started may still be running.
pub const EXTERNAL_WORK_ERROR_CODE: &str = "R016";

/// The key a worker's warehouse-user report takes its event ID from, under its claim.
pub const WAREHOUSE_USER_KEY: &str = "warehouse-user";

/// A worker's report of how many statements it sent without its run tag.
pub const UNTAGGED_STATEMENTS_EVENT: &str = "run_untagged_statements";

/// The key a worker's warehouse-deadline report takes its event ID from, under its claim.
pub const WAREHOUSE_DEADLINE_KEY: &str = "warehouse-deadline";

/// The key that record takes its event ID from, under the lost run's claim, so a run is confirmed once.
pub(crate) const STATEMENTS_CONFIRMED_STOPPED_KEY: &str = "statements-confirmed-stopped";

/// The code a node fails with when a lost run's statements may still write it and the block hasn't reached its age limit.
pub const LOST_RUN_STATEMENTS_ERROR_CODE: &str = "R015";

/// The most group members one scheduler writer turn cancels or skips. The scheduler takes another turn for the rest, so a large group never holds the writer for a turn that grows with its members.
pub(crate) const MEMBER_CHANGES_PER_TURN: usize = 1;
/// Whether group child `r` was retried inside its group: a later attempt of the same member reruns it.
pub const SUPERSEDED_CHILD: &str = "EXISTS(SELECT 1 FROM {prefix}runs s WHERE s.parent_run_id=r.parent_run_id AND s.rerun_of_run_id=r.run_id)";

/// The node states of a node a run built, as a SQL list.
pub(crate) const BUILT_NODE_STATUSES: &str = "'success','warn'";

/// The group run event recorded when a failed member is queued to run again.
pub(crate) const MEMBER_RETRYING_EVENT: &str = "run_member_retrying";

/// On a run whose failed nodes its automatic retry will build again.
pub(crate) const RETRYING_EVENT: &str = "run_retrying";

/// On a queued automatic retry whose nodes a person's rerun took over.
pub(crate) const RETRY_NARROWED_EVENT: &str = "run_retry_narrowed";

/// The group run event recorded when a retried member succeeds.
pub(crate) const MEMBER_RECOVERED_EVENT: &str = "run_member_recovered";

/// A busy group must not keep a retry request planning indefinitely.
pub(crate) const MEMBER_RETRY_PLANS: usize = 3;

pub(crate) const MEMBER_RETRY_AUDIT_TAG: &[u8] = b"member-retry-request";

/// On a member running when a person retried another, the attempt that retry authorized for what it skips, queued once it ends.
pub(crate) const MEMBER_RESUME_HELD_EVENT: &str = "run_member_resume_held";

/// The lease step a group member retry runs as, which names it in writer-budget logs.
pub(crate) const MEMBER_RETRY_OPERATION: &str = "retry-member";

/// A run-failure event names at most this many failed nodes and reports the full count beside them.
pub const RUN_FAILURE_NODE_LIMIT: i64 = 20;

/// Worker namespaces, or runs' scheduler invocations, one delivery listing statement reads.
pub(crate) const RECALL_DELIVERY_CLAIMS_PER_STATEMENT: usize = 50;

/// The event a group member's build records for the nodes it holds back because of how nodes of upstream members ended, each with its root and chain.
pub const NODES_HELD_BACK_EVENT: &str = "run_nodes_held_back";

/// The scheduler's decisions about a run's nodes and its worker, which its location copies into the target's Recall store with the worker's events.
pub(crate) const DELIVERED_SCHEDULER_EVENTS: [&str; 4] = [
    NODES_HELD_BACK_EVENT,
    NODE_WAITS_EVENT,
    NODE_WAITS_CLEARED_EVENT,
    "run_worker_lost",
];

/// How a scheduler invocation, which holds the scheduler's events about one run, names it.
pub(crate) const SCHEDULER_INVOCATION_PREFIX: &str = "scheduler/";

/// Keep a lost worker and its terminal change atomic while leaving room for both changes' projections and notifications.
pub const RUN_CHANGES_PER_TURN: usize = 2;
/// The most node errors one read may ask for.
pub const MAX_NODE_ERRORS_PER_READ: usize = 100;

/// The selected keys one selection page lists unless the request names a size.
pub const SELECTION_PAGE_DEFAULT: u32 = 1_000;
/// The most selected keys one selection page lists.
pub const SELECTION_PAGE_MAX: u32 = 10_000;
