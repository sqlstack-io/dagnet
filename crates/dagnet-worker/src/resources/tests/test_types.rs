pub(super) struct BindingTestCase {
    pub description: &'static str,
    pub amount: u64,
    pub shares: Option<u32>,
    pub expected_success: bool,
}
