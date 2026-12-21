use crate::store_test_types::Backend;

pub(crate) struct MigrationTestCase {
    pub(crate) description: &'static str,
    pub(crate) backend: Backend,
    pub(crate) expected_version: i64,
}
pub(crate) struct ForeignKeyIndexTestCase {
    pub(crate) description: &'static str,
    pub(crate) backend: Backend,
    pub(crate) expected_uncovered: Vec<(String, std::collections::BTreeSet<String>)>,
}
pub(crate) struct CoreTestCase {
    pub(crate) description: &'static str,
    pub(crate) tables: &'static str,
    pub(crate) backend: Backend,
    pub(crate) expected_version: i64,
}
