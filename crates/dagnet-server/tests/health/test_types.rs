use dagnet_store::causes::models::ControlCauseCase;
pub(super) struct SilentProbeTestCase {
    pub(super) description: &'static str,
    pub(super) expected_cause: Option<ControlCauseCase>,
}
use crate::store_test_types::Backend;
use dagnet_server::health::models::TimedRequest;
use std::sync::atomic::Ordering;

#[derive(Clone)]
pub(crate) struct RequestRecording(pub(crate) tokio::sync::mpsc::Sender<(u64, u64, u64)>);
impl dagnet_server::health::types::RequestRecorder for RequestRecording {
    fn finish(timed: &TimedRequest<Self>, _: std::time::Duration) {
        let (turns, waited, longest) = &timed.timings.store.writer;
        timed
            .recording
            .0
            .try_send((
                turns.load(Ordering::Relaxed),
                waited.load(Ordering::Relaxed) / 1000,
                longest.load(Ordering::Relaxed) / 1000,
            ))
            .expect("one request");
    }
}
#[derive(Debug)]
pub(super) struct WriterHolderTestCase {
    pub(super) description: &'static str,
    pub(super) backend: Backend,
    /// The route template the holding writer serves.
    pub(super) route: &'static str,
    /// The operation reported holding the lock, the control database's writer-hold detail once that hold passes the progress interval, the detail before it does, and whether a holder is still reported after the commit.
    pub(super) expected_outcome: (Option<String>, Option<String>, Option<String>, bool),
}
#[derive(Debug)]
pub(super) struct WriterWaitTestCase {
    pub(super) description: &'static str,
    pub(super) backend: Backend,
    /// How long the other writer holds the lock after the request asks for its first turn.
    pub(super) held: std::time::Duration,
    /// The request's turns, and whether its total wait and its longest wait each cover the hold while its second, free turn adds less than the hold.
    pub(super) expected_outcome: (u64, bool, bool, bool),
}
pub(crate) struct WalCheckpointTestCase {
    pub(crate) description: &'static str,
    pub(crate) expected_acknowledged: usize,
    pub(crate) expected_wal_bytes: u64,
}
pub(crate) struct SqliteReclaimTestCase {
    pub(crate) description: &'static str,
    pub(crate) auto_vacuum: &'static str,
    pub(crate) expected_mode: i64,
}
pub(crate) struct ChangeTestCase {
    pub(crate) description: &'static str,
    pub(crate) target: &'static str,
    pub(crate) expected_topics: Vec<dagnet_server::changes::models::ChangeTopic>,
}
