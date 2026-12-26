use crate::recall_delivery::helpers::FakeDeliveryHost;

/// One delivery pass over a fake server and store, and what it should copy and report.
pub(crate) struct DeliveryPassTestCase {
    pub(crate) description: &'static str,
    pub(crate) host: FakeDeliveryHost,
    /// Where the store's retention begins, in hours before the listing.
    pub(crate) since_hours_ago: i64,
    /// Whether the pass starts after its copying deadline.
    pub(crate) deadline_passed: bool,
    pub(crate) expected_copied: &'static [&'static str],
    pub(crate) expected_delivered: u64,
    pub(crate) expected_incomplete: u64,
    pub(crate) expected_missing: u64,
    /// When the oldest missing invocation's run ended, in hours before the listing.
    pub(crate) expected_oldest_missing_hours_ago: Option<i64>,
    pub(crate) expected_error: Option<&'static str>,
    /// How many times the store opened and closed.
    pub(crate) expected_sinks: (usize, usize),
    pub(crate) expected_listings: usize,
}

/// A read over seeded delivery reports and events on one store backend.
pub(crate) struct SeededStoreTestCase {
    pub(crate) description: &'static str,
    pub(crate) backend: crate::store_test_types::Backend,
}

/// An interval a location's environment sets between delivery passes.
pub(crate) struct DeliverySecondsTestCase {
    pub(crate) description: &'static str,
    pub(crate) value: Option<String>,
    pub(crate) expected: Result<Option<u64>, ()>,
}
