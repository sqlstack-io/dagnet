pub(crate) const DGN: &str = "dgn";
pub(super) const OUTSIDE_INPUT: &str = "outside";
pub(super) const STANDALONE_PROJECT: &str = "dagnet_project.toml";
pub(crate) const SECRET_BYTES: usize = 32;
pub(crate) const POLL_SECONDS: u64 = 1;
pub(crate) const LOGIN_SECONDS: u64 = 300;
pub(crate) const REQUEST_SECONDS: u64 = 15;
/// The login mode a server without sign-in for people reports.
pub(crate) const KEYS_ONLY_MODE: &str = "keys";

/// Runs `runs` reads a page while it filters, and the most pages it reads.
pub(super) const RUN_PAGE_SIZE: usize = 100;
pub(super) const RUN_PAGES: usize = 10;
/// Failed nodes whose error `runs show` reads.
pub(super) const NODE_ERRORS_SHOWN: usize = 10;
/// Output lines one read returns at most, as the server caps them.
pub(super) const OUTPUT_PAGE_ROWS: u32 = 2_000;
/// How long `logs --follow` waits before reading new lines.
pub(super) const FOLLOW_POLL_MILLIS: u64 = 1_000;

/// The commands that read runs and their output from the control server.
pub(crate) const RUNS_COMMAND: &str = "runs";
pub(crate) const LOGS_COMMAND: &str = "logs";
pub(crate) const BUILD_COMMAND: &str = "build";
/// The command that plans a run of a published snapshot's job when given `--snapshot`.
pub(crate) const PLAN_COMMAND: &str = "plan";
/// The server route that queues a published job's run.
pub(crate) const RUN_PATH: &str = "/api/control/runs";
/// The server route that plans a published job's run without queuing it.
pub(crate) const RUN_PLAN_PATH: &str = "/api/control/runs/plan";
/// The selector prefix that names a published job.
pub(crate) const JOB_SELECTOR: &str = "job:";
