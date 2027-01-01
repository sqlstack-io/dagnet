//! Cases for the limits PostgreSQL holds the server's sessions to.

use dagnet_store::causes::models::ControlCauseCase;
use dagnet_store::store::models::TransactionMode;

pub(super) struct PoolTestCase {
    pub(super) description: &'static str,
    pub(super) expected_size: u32,
}

pub(super) struct CancelledBeginTestCase {
    pub(super) description: &'static str,
    pub(super) expected_snapshot: (&'static str, &'static str),
}

#[derive(Debug)]
pub(super) struct SessionLimitTestCase {
    pub(super) description: &'static str,
    pub(super) mode: TransactionMode,
    /// `SHOW statement_timeout` and `SHOW idle_in_transaction_session_timeout` inside the transaction.
    pub(super) expected_limits: (&'static str, &'static str),
}

#[derive(Debug)]
pub(super) struct CutOffTestCase {
    pub(super) description: &'static str,
    /// The transaction's mode, the statement that lowers one limit for it, the pause after it, and the statement PostgreSQL cuts off.
    pub(super) session: (TransactionMode, &'static str, u64, &'static str),
    pub(super) expected_report: CutOffReport,
}

#[derive(Debug, PartialEq, Eq)]
pub(super) struct CutOffReport {
    pub(super) cause: Option<ControlCauseCase>,
    pub(super) events: Vec<bool>,
}
