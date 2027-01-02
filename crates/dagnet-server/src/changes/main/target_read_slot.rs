//! Subscribe before opening a transaction so even a change during the read invalidates its result.

use crate::changes::models::{HeldRead, TargetReads};
use crate::changes::types::{ChangeMessage, ReadSlot};
use dagnet_core::digest::main::sha256_hex::sha256_hex;
use std::sync::PoisonError;
use tokio::sync::broadcast::{Sender, error::TryRecvError};
use uuid::Uuid;

/// Lock before starting the read. Always authorize each request, even when a value is held.
pub fn target_read_slot<K: PartialEq + Clone, V>(
    reads: &TargetReads<K, V>,
    sender: Option<&Sender<ChangeMessage>>,
    (location_id, target): (Uuid, &str),
    query: &K,
) -> ReadSlot<V> {
    let Some(sender) = sender else {
        return ReadSlot::default();
    };
    let mut entries = reads.entries.lock().unwrap_or_else(PoisonError::into_inner);
    if let Some(entry) = entries.iter_mut().find(|entry| {
        entry.location_id == location_id && entry.target == target && entry.query == *query
    }) {
        let hash = sha256_hex(target.as_bytes());
        loop {
            match entry.changes.try_recv() {
                Err(TryRecvError::Empty) => return entry.value.clone(),
                Ok(ChangeMessage::Changed {
                    location_id: id,
                    target_hash,
                    topic,
                }) if (!reads.shared_writers && id != location_id)
                    || target_hash != hash
                    || (!reads.topics.is_empty() && !reads.topics.contains(&topic)) =>
                {
                    continue;
                }
                _ => {
                    entry.changes = sender.subscribe();
                    entry.value = ReadSlot::default();
                    return entry.value.clone();
                }
            }
        }
    }
    let value = ReadSlot::default();
    entries.push_front(HeldRead {
        location_id,
        target: target.into(),
        query: query.clone(),
        changes: sender.subscribe(),
        value: value.clone(),
    });
    entries.truncate(16);
    value
}
