/// Selectors a person narrows the job `asset:raw`, `asset:orders`, `check:counted` with, over a snapshot that also holds `asset:other` outside the job.
pub(super) struct ManualNarrowingTestCase {
    pub(super) description: &'static str,
    pub(super) select: &'static str,
    pub(super) exclude: &'static str,
    pub(super) expected_selection: Result<Vec<&'static str>, &'static str>,
}
