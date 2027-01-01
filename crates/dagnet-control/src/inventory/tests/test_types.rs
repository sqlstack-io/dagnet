#[derive(Debug)]
pub(super) struct OverrideTestCase {
    pub(super) description: &'static str,
    pub(super) values: &'static [&'static str],
    pub(super) expected_requests: Option<serde_json::Value>,
}
