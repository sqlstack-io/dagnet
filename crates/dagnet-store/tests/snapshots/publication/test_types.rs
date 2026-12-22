use crate::store_test_types::Backend;

pub(crate) struct PublicationTestCase {
    pub(crate) description: &'static str,
    pub(crate) backend: Backend,
    pub(crate) expected_generations: [i64; 3],
}
