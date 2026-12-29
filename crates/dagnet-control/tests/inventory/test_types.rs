use crate::store_test_types::Backend;

pub(crate) struct PlacementTestCase {
    pub(crate) description: &'static str,
    pub(crate) shared: bool,
    pub(crate) cpu_host: uuid::Uuid,
    pub(crate) expected_missing: &'static [&'static str],
}

pub(crate) struct SessionTestCase {
    pub(crate) description: &'static str,
    pub(crate) backend: Backend,
    pub(crate) expected_hosts: [usize; 3],
}

pub(crate) struct LeaseTestCase {
    pub(crate) description: &'static str,
    pub(crate) backend: Backend,
    pub(crate) expected_share: i64,
}
