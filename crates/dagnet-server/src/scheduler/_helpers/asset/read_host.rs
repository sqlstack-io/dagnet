//! What asset projects show of their published jobs, triggers and snapshots.
use crate::declarations::types::PublishedReadHost;
use crate::scheduler::models::AssetRunHost;
use dagnet_store::store::errors::ControlError;
use dagnet_store::store::models::{ControlTransaction, Parameter};
use serde_json::Value;
use std::collections::BTreeMap;
use uuid::Uuid;

impl PublishedReadHost for AssetRunHost {
    type Work = Value;
    type ShownWork = Value;
    fn shown_work(work: &Value) -> Value {
        work.clone()
    }
    /// Asset locations publish no connection settings.
    type Connection = Value;
    async fn connections(
        transaction: ControlTransaction,
        _: Vec<Parameter>,
    ) -> Result<(ControlTransaction, BTreeMap<Uuid, Value>), ControlError> {
        Ok((transaction, BTreeMap::new()))
    }
}
