//! Replace one host's inventory within its authorized session update.

use crate::inventory::models::Unit;
use dagnet_store::store::errors::ControlError;
use dagnet_store::store::main::query::query;
use dagnet_store::store::models::{ControlTransaction, Parameter};
use uuid::Uuid;

pub async fn replace_units(
    tx: ControlTransaction,
    id: Uuid,
    units: &[Unit],
) -> Result<ControlTransaction, ControlError> {
    let (mut tx, _) = query(
        tx,
        "DELETE FROM {prefix}sandbox_worker_units WHERE session_id=$1",
        vec![Parameter::Id(id)],
    )
    .await?;
    let source = tx.json_rows(
        "$2",
        &[
            ("unit_id", "text"),
            ("kind", "text"),
            ("capacity_microunits", "bigint"),
            ("divisible", "boolean"),
            ("memory_bytes", "bigint"),
            ("live_free_bytes", "bigint"),
            ("attributes", "jsonb"),
        ],
    );
    let sql = format!(
        "INSERT INTO {{prefix}}sandbox_worker_units (session_id,unit_id,kind,capacity_microunits,divisible,memory_bytes,live_free_bytes,attributes) \
        SELECT $1,unit_id,kind,capacity_microunits,divisible,memory_bytes,live_free_bytes,attributes FROM {source}"
    );
    for chunk in
        ControlTransaction::json_chunks(units.iter().map(|unit| serde_json::json!(unit)).collect())
    {
        (tx, _) = query(
            tx,
            &sql,
            vec![Parameter::Id(id), Parameter::Json(chunk.into())],
        )
        .await?;
    }
    Ok(tx)
}
