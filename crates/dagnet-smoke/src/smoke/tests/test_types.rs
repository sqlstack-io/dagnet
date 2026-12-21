pub(super) struct LeaseTestCase {
    pub description: &'static str,
    pub amount: u64,
    pub expected_claims: usize,
}
