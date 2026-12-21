pub(super) struct PlacementTestCase {
    pub description: &'static str,
    pub queue: &'static [(&'static str, u64, u64)],
    pub expected_index: Option<usize>,
}
