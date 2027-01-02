use crate::store_test_types::Backend;

pub(crate) struct ItemClaimTestCase {
    pub(crate) description: &'static str,
    pub(crate) backend: Backend,
    pub(crate) expected_events: usize,
}
