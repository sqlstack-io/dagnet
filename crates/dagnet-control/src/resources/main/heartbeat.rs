//! Renew an incarnation, never resurrect one after losing its grants.

use crate::resources::_helpers::records::encode;
use crate::resources::constants::HEARTBEAT_TTL_MS;
use crate::resources::models::Heartbeat;
use dagnet_store::store::errors::ControlError;
use dagnet_store::store::main::{query::query, write::write};
use dagnet_store::store::models::{ControlStore, Parameter};
use std::collections::BTreeSet;

pub async fn heartbeat(store: &ControlStore, report: &Heartbeat) -> Result<(), ControlError> {
    let mut ids: BTreeSet<&str> = BTreeSet::new();
    for unit in &report.units {
        if unit.unit_id.is_empty()
            || unit.kind.is_empty()
            || unit.capacity_micros == 0
            || !ids.insert(&unit.unit_id)
        {
            return Err(ControlError::Invalid(
                "invalid or duplicate resource unit".into(),
            ));
        }
    }
    write(store, |tx| async move {
        let now = tx.now.timestamp_millis();
        let worker = report.worker_id.to_string();
        let (tx, rows) = query(
            tx,
            "INSERT INTO {prefix}resource_pools(worker_id,pool,enforcement,expires_ms) \
             VALUES($1,$2,$3,$4) \
             ON CONFLICT(worker_id) \
             DO UPDATE SET enforcement=excluded.enforcement,expires_ms=excluded.expires_ms \
             WHERE {prefix}resource_pools.pool=excluded.pool \
             AND {prefix}resource_pools.expires_ms>$5 \
             RETURNING worker_id",
            vec![
                Parameter::Text(worker.clone()),
                Parameter::Text(report.pool.clone()),
                encode(&report.enforcement)?,
                Parameter::Integer(now + HEARTBEAT_TTL_MS),
                Parameter::Integer(now),
            ],
        )
        .await?;
        if rows.is_empty() {
            return Err(ControlError::Fenced(None));
        }
        let (tx, _) = query(
            tx,
            "INSERT INTO {prefix}resource_units(worker_id,units) \
             VALUES($1,$2) \
             ON CONFLICT(worker_id) \
             DO UPDATE SET units=excluded.units",
            vec![Parameter::Text(worker), encode(&report.units)?],
        )
        .await?;
        Ok((tx, ()))
    })
    .await
}
