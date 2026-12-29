//! The generations of its snapshot's name an asset run builds and was queued on, read when the run is shown.

use std::collections::{BTreeMap, BTreeSet};

use uuid::Uuid;

use crate::runs::types::RunHost;
use crate::scheduler::models::{AssetRunHost, AssetRunRecord, RunPublication};
use dagnet_store::store::errors::ControlError;
use dagnet_store::store::main::query::query;
use dagnet_store::store::models::{ControlTransaction, Parameter};

/// `runs` with the name each one's snapshot was published under, the generation of it the run builds, and the one it was queued on when it moved to a newer one; a move event's payload comes back parsed from SQLite's JSON column and as text from PostgreSQL's TEXT one.
pub(crate) async fn with_generations(
    transaction: ControlTransaction,
    mut runs: Vec<AssetRunRecord>,
) -> Result<(ControlTransaction, Vec<AssetRunRecord>), ControlError> {
    if runs.is_empty() {
        return Ok((transaction, runs));
    }
    let mut parameters = vec![Parameter::Text(
        AssetRunHost::MEMBER_NEWER_VERSION_EVENT.into(),
    )];
    parameters.extend(
        runs.iter()
            .map(|run| Parameter::Text(run.run_id.to_string())),
    );
    let (transaction, rows) = query(
        transaction,
        &format!(
            "SELECT run_id, payload_json FROM {{prefix}}lifecycle_event_log WHERE event_type=$1 AND run_id IN ({})",
            Parameter::placeholders(2..=runs.len() + 1)
        ),
        parameters,
    )
    .await?;
    let mut queued_on: BTreeMap<Uuid, Uuid> = BTreeMap::new();
    let invalid = |error: serde_json::Error| ControlError::Invalid(error.to_string());
    for row in rows {
        let payload: serde_json::Value = match &row["payload_json"] {
            serde_json::Value::String(text) => serde_json::from_str(text).map_err(invalid)?,
            other => other.clone(),
        };
        if payload["version"].get("group_generation").is_some() {
            continue;
        }
        queued_on.insert(
            serde_json::from_value(row["run_id"].clone()).map_err(invalid)?,
            serde_json::from_value(payload["version"]["queued_snapshot_id"].clone())
                .map_err(invalid)?,
        );
    }
    let snapshots: BTreeSet<Uuid> = runs
        .iter()
        .map(|run| run.snapshot_id)
        .chain(queued_on.values().copied())
        .collect();
    let (transaction, published) = publications(transaction, &snapshots).await?;
    for run in &mut runs {
        if let Some(publication) = published.get(&run.snapshot_id) {
            run.snapshot_name = Some(publication.name.clone());
            run.name_generation = Some(publication.generation);
            run.git_branch = publication.source.branch.clone();
            run.git_revision = publication.source.commit.clone();
            run.git_dirty = publication.source.dirty;
        }
        run.queued_generation = queued_on
            .get(&run.run_id)
            .and_then(|snapshot_id| published.get(snapshot_id))
            .map(|publication| publication.generation);
    }
    Ok((transaction, runs))
}

/// The name and generation each of `snapshots` was published as.
async fn publications(
    transaction: ControlTransaction,
    snapshots: &BTreeSet<Uuid>,
) -> Result<(ControlTransaction, BTreeMap<Uuid, RunPublication>), ControlError> {
    let (transaction, rows) =
        dagnet_store::store::main::query_records::query_records::<RunPublication>(
            transaction,
            &format!(
                "SELECT snapshot_id, name, generation, source FROM {{prefix}}publications \
             WHERE generation IS NOT NULL AND snapshot_id IN ({})",
                Parameter::placeholders(1..=snapshots.len())
            ),
            snapshots.iter().map(|id| Parameter::Id(*id)).collect(),
        )
        .await?;
    let published: BTreeMap<_, _> = rows.into_iter().map(|row| (row.snapshot_id, row)).collect();
    Ok((transaction, published))
}
