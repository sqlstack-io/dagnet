pub(crate) struct EnvironmentTestCase {
    pub(crate) description: &'static str,
    /// Hours since a task process last started from the environment.
    pub(crate) used_hours_ago: u64,
    /// Whether a task process holds the environment's lock while the prune runs.
    pub(crate) locked: bool,
    pub(crate) expected_kept: bool,
}
