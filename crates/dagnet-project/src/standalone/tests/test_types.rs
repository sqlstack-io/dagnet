pub(super) struct RunTestCase {
    pub(super) description: &'static str,
    pub(super) targets: &'static str,
    pub(super) expected_pair: Result<(u32, u32), &'static str>,
}
