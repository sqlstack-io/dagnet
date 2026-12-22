use crate::platform::models::SnapshotRecord;
use dagnet_store::store::errors::ControlError;
use std::collections::BTreeMap;

use dagnet_store::store::main::query::query;
use dagnet_store::store::models::{ControlTransaction, Parameter};

pub async fn publish_jobs<J: serde::Serialize>(
    mut transaction: ControlTransaction,
    snapshot: &SnapshotRecord,
    jobs: &BTreeMap<String, J>,
    groups: &BTreeMap<String, crate::groups::models::JobGroupDefinition<J>>,
) -> Result<ControlTransaction, ControlError> {
    (transaction, _) = query(
        transaction,
        "DELETE FROM {prefix}jobs WHERE location_id=$1 AND target=$2",
        vec![
            Parameter::Id(snapshot.location_id),
            Parameter::Text(snapshot.target.clone()),
        ],
    )
    .await?;
    let jobs: Vec<_> = jobs
        .iter()
        .map(|(name, job)| (name, "job", job))
        .chain(
            groups
                .iter()
                .map(|(name, group)| (name, "group", &group.job)),
        )
        .collect();
    if jobs.is_empty() {
        return Ok(transaction);
    }
    let rows =
        serde_json::to_value(jobs).map_err(|error| ControlError::Invalid(error.to_string()))?;
    let source = if transaction.is_postgres() {
        "j.value->>0, j.value->>1, j.value->2 FROM jsonb_array_elements(CAST($4 AS JSONB)) AS j(value)"
    } else {
        "json_extract(value, '$[0]'), json_extract(value, '$[1]'), json_extract(value, '$[2]') FROM json_each($4)"
    };
    let (transaction, _) = query(
        transaction,
        &format!("INSERT INTO {{prefix}}jobs (location_id, target, snapshot_id, job_key, kind, definition_json) SELECT $1, $2, $3, {source}"),
        vec![Parameter::Id(snapshot.location_id), Parameter::Text(snapshot.target.clone()), Parameter::Id(snapshot.snapshot_id), Parameter::Json(rows)],
    ).await?;
    Ok(transaction)
}
