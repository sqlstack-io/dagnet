pub(super) struct RetentionTestCase {
    pub(super) description: &'static str,
    pub(super) value: Option<&'static str>,
    pub(super) expected_seconds: Result<u64, ()>,
}

pub(super) struct CleanupTestCase {
    pub(super) description: &'static str,
    pub(super) runs: usize,
    pub(super) expected_remaining: usize,
}

pub(super) struct LaunchTestCase {
    pub(super) description: &'static str,
    pub(super) observed: &'static str,
    pub(super) expected_degraded: bool,
}
