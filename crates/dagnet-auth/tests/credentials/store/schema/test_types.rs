pub(crate) struct CrashRecoveryTestCase {
    pub(crate) description: &'static str,
    pub(crate) expected_acknowledged: usize,
}
pub(crate) struct FirstOpenTestCase {
    pub(crate) description: &'static str,
    /// Connections opening the same new store file at once.
    pub(crate) openers: usize,
    /// New store files, each opened by every opener.
    pub(crate) rounds: usize,
    pub(crate) expected_failures: Vec<String>,
}

pub(crate) struct WalGrowthTestCase {
    pub(crate) description: &'static str,
    pub(crate) commits: usize,
    pub(crate) row_bytes: usize,
    pub(crate) expected_max_wal_bytes: u64,
}
