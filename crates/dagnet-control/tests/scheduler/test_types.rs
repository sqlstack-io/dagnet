//! Leadership scenarios run independently on both supported engines.

use crate::store_test_types::Backend;
pub(crate) struct HistoryTestCase {
    pub(crate) description: &'static str,
    pub(crate) backend: Backend,
    pub(crate) expected_seconds: [i64; 3],
}

pub(crate) struct LeadershipTestCase {
    pub(crate) description: &'static str,
    pub(crate) backend: Backend,
    pub(crate) expected_epoch: i64,
}
pub(crate) struct BusyWriterLeaseTestCase {
    pub(crate) description: &'static str,
    pub(crate) backend: Backend,
    /// How long another transaction holds the writer lock: past the lease's time to live.
    pub(crate) hold: std::time::Duration,
    /// Whether each renewal while the writer is held succeeds within a renewal interval, and whether the scheduler still leads once the writer lets go.
    pub(crate) expected_outcome: (Vec<bool>, bool),
}
pub(crate) struct HeldLeaseRowTestCase {
    pub(crate) description: &'static str,
    pub(crate) backend: Backend,
    /// Whether a renewal while another session holds the lease row fails as an outage to wait out, and whether the next renewal succeeds once the row is free.
    pub(crate) expected_outcome: (bool, bool),
}
pub(crate) struct SlowRenewalTestCase {
    pub(crate) description: &'static str,
    pub(crate) backend: Backend,
    /// Whether the renewal succeeded, how many warnings it logged, what each says it waited on and which writer held the lock, and how long each says it had waited.
    pub(crate) expected_outcome: (bool, usize, Vec<(String, String)>, Vec<u64>),
}
pub(crate) struct LateRenewalTestCase {
    pub(crate) description: &'static str,
    pub(crate) backend: Backend,
    /// How many other holders take the lapsed lease before the late renewal: none, or one.
    pub(crate) takeovers: usize,
    pub(crate) expected_lines: Vec<String>,
}
