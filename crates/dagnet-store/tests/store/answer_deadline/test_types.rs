//! Cases for a control database that stops answering.

use std::time::Duration;

use dagnet_store::store::models::TransactionMode;

#[derive(Debug)]
pub(super) struct SilentStatementTestCase {
    pub(super) description: &'static str,
    pub(super) mode: TransactionMode,
    /// Whether the statement failed in time, as a lost connection the server waits out.
    pub(super) expected_failure: Result<Option<(bool, bool)>, ()>,
}

#[derive(Debug)]
pub(super) struct SlowSetupTestCase {
    pub(super) description: &'static str,
    /// A wait shorter than any migration statement takes.
    pub(super) deadline: Duration,
    pub(super) expected_schema_versions: usize,
}
pub(crate) struct SilencingProxy {
    pub(crate) pool: sqlx_postgres::PgPool,
    pub(crate) silence: tokio::sync::watch::Sender<bool>,
    pub(crate) task: tokio::task::JoinHandle<()>,
}
pub(crate) struct ChangeRelayTestCase {
    pub(crate) description: &'static str,
    pub(crate) payloads: &'static [&'static str],
    pub(crate) silence_listener: bool,
    pub(crate) expected_relay_running: bool,
}
