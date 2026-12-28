use crate::health::models::{ServerHealth, StoredLocationReport};
use dagnet_store::store::errors::ControlError;

/// A host's task-process-start transaction, bounded by the same deadline as its heartbeats.
pub trait RunStart {
    fn record_start(
        store: &dagnet_store::store::models::ControlStore,
        claim: (uuid::Uuid, uuid::Uuid),
        event_id: uuid::Uuid,
    ) -> impl Future<Output = Result<bool, ControlError>> + Send;
}

/// The health loop can use only these reserved reads, never a control writer.
pub trait ControlProbe: Send + Sync {
    fn attach(&self, health: &ServerHealth);
    fn locations(
        &self,
    ) -> impl Future<Output = Result<Vec<StoredLocationReport>, ControlError>> + Send;
    fn diagnose(&self, health: &ServerHealth) -> impl Future<Output = ()> + Send;
}

/// The host decides which requests to log or retain, including interrupted responses.
pub trait RequestRecorder: Clone + Send + Sync + 'static {
    fn finish(timed: &crate::health::models::TimedRequest<Self>, took: std::time::Duration);
}
