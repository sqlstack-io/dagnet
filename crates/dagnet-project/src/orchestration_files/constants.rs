/// The group table that sets how members wait for and react to the jobs they depend on.
pub(crate) const DEPENDENCIES_KEY: &str = "dependencies";
/// The `[dependencies]` setting for when a member starts, and its values.
pub(crate) const WAIT_FOR_KEY: &str = "wait_for";
pub(crate) const WAIT_FOR_VALUES: [&str; 2] = ["job", "node"];
/// The `[dependencies]` setting for a failed dependency, and its values.
pub(crate) const DEPENDENCY_FAILURE_KEY: &str = "on_failure";
pub(crate) const DEPENDENCY_FAILURE_VALUES: [&str; 3] = ["partial", "skip", "run"];
/// The member `[dependencies.<member>]` setting for the latest time it starts, whether or not the jobs it depends on have ended.
pub(crate) const START_BY_KEY: &str = "start_by";
/// The member `[dependencies.<member>]` setting for the earliest time it starts, however early the jobs it depends on end.
pub(crate) const NOT_BEFORE_KEY: &str = "not_before";
/// The key of a member's `wait_for` table listing the members it does not wait for.
pub(crate) const EXCLUDE_KEY: &str = "exclude";
/// A `start_by` hour is below this.
pub(crate) const HOURS_IN_A_DAY: u8 = 24;
/// A `start_by` minute is below this.
pub(crate) const MINUTES_IN_AN_HOUR: u8 = 60;
/// The fewest and most runs `retry.attempts` allows, the first run included.
pub const ATTEMPTS_RANGE: (u8, u8) = (2, 11);
/// The shortest and longest `retry.delay_seconds`, a day.
pub const RETRY_DELAY_RANGE: (u32, u32) = (0, 86_400);
/// The retry table, and the keys of its run count and delay.
pub(crate) const RETRY_TABLE: &str = "retry";
pub(crate) const RETRY_ATTEMPTS_KEY: &str = "attempts";
pub(crate) const RETRY_DELAY_KEY: &str = "delay_seconds";
