use crate::store_test_types::Backend;

pub(crate) struct ResultTestCase {
    pub(crate) description: &'static str,
    pub(crate) backend: Backend,
    pub(crate) expected_rows: usize,
}
