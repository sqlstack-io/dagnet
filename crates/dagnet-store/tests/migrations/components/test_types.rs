use crate::store_test_types::Backend;

pub(crate) struct MigrationTestCase {
    pub(crate) description: &'static str,
    pub(crate) backend: Backend,
    pub(crate) expected_version: i64,
}
