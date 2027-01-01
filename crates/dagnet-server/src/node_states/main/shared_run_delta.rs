//! One read per changed run across subscribers. Apply person-specific masking after this returns.

use crate::changes::models::ChangeTopic;
use crate::changes::types::ChangeMessage;
use crate::node_states::models::{HeldRunDelta, NodeStatesWatch};
use crate::node_states::types::NodeStateHost;
use dagnet_store::store::errors::ControlError;
use serde_json::Value;
use std::sync::PoisonError;
use tokio::sync::broadcast::{Receiver, error::TryRecvError};
use uuid::Uuid;

/// The stream and watch must belong to the same target. Never cache a person's grant decision.
pub async fn shared_run_delta<H: NodeStateHost>(
    watch: &NodeStatesWatch<H>,
    (id, receiver, view): (
        Uuid,
        &Receiver<ChangeMessage>,
        &crate::runs::models::RunView,
    ),
    read: impl Future<Output = Result<Value, ControlError>>,
) -> Result<Value, ControlError> {
    let value = {
        let mut held = watch
            .entry
            .runs
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        held.retain_mut(|row| {
            if row.id != id {
                return true;
            }
            loop {
                match row.changes.try_recv() {
                    Err(TryRecvError::Empty) => return true,
                    Ok(ChangeMessage::Changed {
                        topic: ChangeTopic::Run(changed),
                        ..
                    }) if changed == id => return false,
                    Ok(ChangeMessage::Changed {
                        topic: ChangeTopic::Runs | ChangeTopic::Snapshot,
                        target_hash,
                        ..
                    }) if target_hash == watch.entry.target_hash => return false,
                    Ok(ChangeMessage::Changed { .. }) => continue,
                    _ => return false,
                }
            }
        });
        if let Some(row) = held.iter().find(|row| row.id == id && row.view == *view) {
            row.value.clone()
        } else {
            let row = HeldRunDelta {
                id,
                view: view.clone(),
                changes: receiver.resubscribe(),
                value: Default::default(),
            };
            let value = row.value.clone();
            held.push_front(row);
            held.truncate(16);
            value
        }
    };
    value.get_or_try_init(|| read).await.cloned()
}
