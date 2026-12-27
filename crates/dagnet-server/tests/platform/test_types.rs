//! The runs and events a retention test seeds, and what each case expects of them.

pub(crate) struct SeededRun {
    pub(crate) label: &'static str,
    /// Days ago it ended; unfinished when absent.
    pub(crate) ended_days_ago: Option<i64>,
    pub(crate) parent: Option<&'static str>,
    pub(crate) rerun_of: Option<&'static str>,
    pub(crate) output_stored: bool,
    /// Where its node's success was recorded; undecided when absent.
    pub(crate) finished_storage_id: Option<i64>,
}

pub(crate) struct SeededEvent {
    pub(crate) label: &'static str,
    pub(crate) days_ago: i64,
    pub(crate) producer: &'static str,
    pub(crate) run: Option<&'static str>,
}

pub(crate) struct RetainedTestCase {
    pub(crate) description: &'static str,
    pub(crate) label: &'static str,
    pub(crate) expected_kept: bool,
}

/// A seeded run's ID, how long ago it ended, its parent's and retried run's IDs, and whether its output is stored.
pub(crate) type SeededRow = (
    uuid::Uuid,
    Option<chrono::TimeDelta>,
    Option<uuid::Uuid>,
    Option<uuid::Uuid>,
    bool,
);

pub(crate) struct HeartbeatTestCase {
    pub(crate) description: &'static str,
    pub(crate) backend: crate::store_test_types::Backend,
    /// Check-ins kept after one server checks in twice in a window, after another checks in, and after retention.
    pub(crate) expected_heartbeats: [i64; 3],
}

pub(crate) struct RetentionPageTestCase {
    pub(crate) description: &'static str,
    pub(crate) page: &'static str,
    pub(crate) expected_index: &'static str,
}
