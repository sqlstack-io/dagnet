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
