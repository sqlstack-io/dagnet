//! A target's publications as a person browses them, from their stored rows.

use std::collections::BTreeMap;

use chrono::{DateTime, Utc};
use serde_json::Value;
use uuid::Uuid;

use crate::snapshots::_helpers::change_details::with_detail;
use crate::snapshots::models::{PublishedChange, PublishedSnapshot};
use dagnet_store::store::errors::ControlError;
use dagnet_store::store::main::decode_row::decode_row;
use dagnet_store::store::types::Row;

/// Each publication's changes, a changed node's with what changed when both its stored definitions remain; role names stay hidden from people who cannot assign roles.
pub(crate) fn published_changes(
    rows: Vec<Row>,
    (names_roles, definitions): (bool, &BTreeMap<String, Value>),
) -> Result<BTreeMap<Uuid, Vec<PublishedChange>>, ControlError> {
    let mut changes: BTreeMap<Uuid, Vec<PublishedChange>> = BTreeMap::new();
    for row in rows {
        let snapshot_id = id_of(&row)?;
        let stored = |key: &str| definitions.get(row[key].as_str().unwrap_or_default());
        let compared = stored("before_hash").zip(stored("after_hash"));
        let mut change: PublishedChange = decode_row(row)?;
        if let Some(definitions) = compared {
            change = with_detail(change, definitions);
        }
        if !names_roles && change.subject_key.starts_with("role:") {
            change.subject_key = "role:".into();
        }
        changes.entry(snapshot_id).or_default().push(change);
    }
    Ok(changes)
}

/// The publications, newest first, each with its changes and connection settings.
pub(crate) fn published_snapshots<C>(
    rows: Vec<Row>,
    mut changes: BTreeMap<Uuid, Vec<PublishedChange>>,
    mut connections: BTreeMap<Uuid, C>,
) -> Result<Vec<PublishedSnapshot<C>>, ControlError> {
    rows.into_iter()
        .map(|row| {
            let mut snapshot = snapshot_of(row)?;
            snapshot.changes = changes.remove(&snapshot.snapshot_id).unwrap_or_default();
            snapshot.connection = connections.remove(&snapshot.snapshot_id);
            Ok(snapshot)
        })
        .collect()
}

fn snapshot_of<C>(row: Row) -> Result<PublishedSnapshot<C>, ControlError> {
    let snapshot_id = id_of(&row)?;
    let text = |key: &str| row[key].as_str().map(String::from);
    let published_at: DateTime<Utc> = serde_json::from_value(row["published_at"].clone())
        .map_err(|error| ControlError::Invalid(format!("stored publication time: {error}")))?;
    Ok(PublishedSnapshot {
        snapshot_id,
        generation: row["generation"].as_i64().unwrap_or_default(),
        git_revision: text("git_revision"),
        git_dirty: row["git_dirty"].as_i64() == Some(1),
        git_author: text("git_author"),
        environment_hash: text("environment_hash").unwrap_or_default(),
        version: text("version").unwrap_or_default(),
        published_at,
        changes: Vec::new(),
        connection: None,
    })
}

fn id_of(row: &Row) -> Result<Uuid, ControlError> {
    serde_json::from_value(row["snapshot_id"].clone())
        .map_err(|error| ControlError::Invalid(format!("stored snapshot id: {error}")))
}
