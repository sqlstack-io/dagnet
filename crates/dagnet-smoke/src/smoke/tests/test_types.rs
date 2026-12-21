pub(super) struct LeaseTestCase {
    pub description: &'static str,
    pub amount: u64,
    pub expected_claims: usize,
}

pub(super) struct PublicationTestCase {
    pub description: &'static str,
    pub name: &'static str,
    pub result: Result<(), &'static str>,
    pub expected_generation: Option<i64>,
    pub expected_current: i64,
}
