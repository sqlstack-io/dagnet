//! Keep host-supplied generations and server-allocated generations on the same staging path.
use dagnet_core::snapshot::models::PreparedSnapshot;
use serde_json::Value;
use uuid::Uuid;

use crate::snapshots::_helpers::publication::membership;
use crate::snapshots::_helpers::staging::stage_bodies;
use crate::snapshots::models::StagedSnapshot;
use crate::store::errors::ControlError;
use crate::store::main::begin::begin;
use crate::store::main::query::query;
use crate::store::models::{ControlStore, ControlTransaction, Parameter, TransactionMode};

use crate::snapshots::_helpers::publication::store_contents;
use crate::snapshots::_helpers::staging::insert_missing_bodies;
use crate::snapshots::models::Generation;
pub(crate) async fn stage<'a>(
    store: &ControlStore,
    (location_id, target): (Uuid, &'a str),
    generation: Option<i64>,
    prepared: &'a PreparedSnapshot,
) -> Result<(ControlTransaction, StagedSnapshot<'a>), ControlError> {
    let bodies = prepared.bodies();
    let transaction = require_newer(
        begin(store, TransactionMode::Read).await?,
        location_id,
        target,
        generation,
    )
    .await?;
    stage_bodies(transaction, &bodies).await?;
    let rows = membership(&prepared.nodes);
    let transaction = require_newer(
        begin(store, TransactionMode::Publish).await?,
        location_id,
        target,
        generation,
    )
    .await?;
    Ok((
        transaction,
        StagedSnapshot {
            location_id,
            target,
            prepared,
            bodies,
            rows,
        },
    ))
}

async fn require_newer(
    transaction: ControlTransaction,
    location_id: Uuid,
    target: &str,
    generation: Option<i64>,
) -> Result<ControlTransaction, ControlError> {
    let Some(generation) = generation else {
        return Ok(transaction);
    };
    let (transaction, previous) = query(transaction,
        "SELECT s.generation FROM {prefix}current_snapshots c JOIN {prefix}snapshots s ON s.snapshot_id=c.snapshot_id \
         WHERE c.location_id=$1 AND c.target=$2",
        vec![Parameter::Id(location_id), Parameter::Text(target.to_owned())]).await?;
    if previous
        .first()
        .and_then(|row| row.get("generation"))
        .and_then(Value::as_i64)
        .is_some_and(|current| current >= generation)
    {
        return Err(ControlError::StaleGeneration);
    }
    Ok(transaction)
}

pub(crate) async fn publish(
    transaction: ControlTransaction,
    snapshot_id: Uuid,
    staged: StagedSnapshot<'_>,
    name: Option<&str>,
) -> Result<ControlTransaction, ControlError> {
    let transaction = insert_missing_bodies(transaction, &staged.bodies).await?;
    let transaction = store_contents(
        transaction,
        Generation {
            snapshot_id,
            location_id: staged.location_id,
            target: staged.target,
            name,
        },
        staged.prepared,
        staged.rows,
    )
    .await?;
    if name.is_some() {
        return Ok(transaction);
    }
    let (transaction, _) = query(
        transaction,
        "INSERT INTO {prefix}current_snapshots (location_id, target, snapshot_id) VALUES ($1,$2,$3) \
         ON CONFLICT (location_id, target) DO UPDATE SET snapshot_id=excluded.snapshot_id",
        vec![
            Parameter::Id(staged.location_id),
            Parameter::Text(staged.target.to_owned()),
            Parameter::Id(snapshot_id),
        ],
    )
    .await?;
    Ok(transaction)
}
