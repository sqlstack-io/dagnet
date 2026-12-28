/// Selectors a person narrows the job `asset:raw`, `asset:orders`, `check:counted` with, over a snapshot that also holds `asset:other` outside the job.
pub(super) struct ManualNarrowingTestCase {
    pub(super) description: &'static str,
    pub(super) select: &'static str,
    pub(super) exclude: &'static str,
    pub(super) expected_selection: Result<Vec<&'static str>, &'static str>,
}

/// A report holding `backlog` bytes when the server reads at most one poll's worth of it and the task process then writes again.
pub(super) struct TaskProcessReportTestCase {
    pub(super) description: &'static str,
    pub(super) backlog: usize,
    pub(super) expected_len: usize,
}
