pub(super) struct RunsInvocationsTestCase {
    pub(super) description: &'static str,
    /// Extra events in each listed scheduler invocation, and `run_claimed` events of runs not listed, in the heavy store.
    pub(super) heavy_store: (u32, u32),
    /// The listed runs' namespaces as (run index, namespaces), task process names written with `{claim}`.
    pub(super) expected_namespaces: Vec<(usize, Vec<&'static str>)>,
    /// How much slower the heavy store's listing may be than the light store's.
    pub(super) expected_max_ratio: f64,
}
