/// Seconds one delivery pass copies for before it reports and leaves the rest to the next.
pub const RECALL_DELIVERY_PASS_SECONDS: u64 = 60;
/// Characters of a failed pass's redacted error that its report keeps.
pub const RECALL_DELIVERY_ERROR_CHARACTERS: usize = 500;
/// The health kind of a location's Recall delivery report.
pub const RECALL_DELIVERY_KIND: &str = "recall_delivery";
/// Hours of Recall delivery reports a backlog read covers; a location reports about every five minutes.
pub const RECALL_REPORT_WINDOW_HOURS: i64 = 24;
/// How long the oldest waiting run may wait for the target's store, or passes keep failing, before the target is listed.
pub const RECALL_BACKLOG_GRACE_MINUTES: i64 = 60;
/// The longest a location's delivery pass may take to reply: its copy budget, plus listing and the store's own checks. A pass lists the runs it vouches for no earlier than this before its report arrives.
pub const RECALL_DELIVERY_REPLY_SECONDS: u32 = 5 * 60;
/// How long one of the day's 288 listings runs, which brackets the reports that read a run's slice.
pub(crate) const SLICE_REPORT_SECONDS: i64 = 300;
/// At most this many reports of those listings, newest first.
pub(crate) const SLICE_REPORTS: i64 = 8;
/// A pass that copied everything it could.
pub(crate) const SUCCEEDED: &str = "payload->'report'->'health'->>'error' IS NULL";
/// A pass that counted what the store lacked, including one that stopped after counting; one that could not read the store counts every listed run as missing.
pub(crate) const COUNTED: &str = "(payload->'report'->'health'->>'error' IS NULL \
     OR payload->'report'->'health'->>'oldest_missing_at' IS NOT NULL)";
/// When a location's first delivery pass runs after it starts, once its first publication has had time to settle.
pub const RECALL_DELIVERY_FIRST_PASS: std::time::Duration = std::time::Duration::from_secs(30);
/// Time between a location's delivery passes.
pub const RECALL_DELIVERY_INTERVAL: std::time::Duration = std::time::Duration::from_secs(5 * 60);
/// The longest time between delivery passes a location accepts: a pass reads the daily slice before its own, so passes further apart skip runs.
pub const RECALL_DELIVERY_MAX_SECONDS: u64 = 600;
