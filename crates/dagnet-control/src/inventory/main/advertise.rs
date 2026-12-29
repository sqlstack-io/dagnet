//! Register or refresh the built-in worker. An expired session can never renew itself.

use chrono::TimeDelta;
use uuid::Uuid;

use crate::inventory::constants::SESSION_TTL;
use crate::inventory::models::Unit;
use dagnet_store::store::errors::ControlError;
use dagnet_store::store::main::{query::query, write::write};
use dagnet_store::store::models::{ControlStore, ControlTransaction, Parameter};

/// Pass no session on startup, then the returned session on each heartbeat.
pub async fn advertise(
    store: &ControlStore,
    (host, session): (Uuid, Option<Uuid>),
    units: &[Unit],
) -> Result<Uuid, ControlError> {
    write(store, |mut tx| async move {
        let now = tx.now;
        let expires = now + TimeDelta::seconds(SESSION_TTL.as_secs() as i64);
        let id = session.unwrap_or_else(Uuid::now_v7);
        let sql = if session.is_some() {
            "UPDATE {prefix}sandbox_worker_sessions SET last_seen_at=$3,expires_at=$4 \
             WHERE host_id=$1 AND session_id=$2 AND principal_id IS NULL AND expires_at>$3 RETURNING session_id"
        } else {
            (tx, _) = query(tx,
                "DELETE FROM {prefix}sandbox_worker_sessions WHERE host_id=$1 AND expires_at<=$2 \
                 AND NOT EXISTS (SELECT 1 FROM {prefix}node_resource_leases l \
                 WHERE l.session_id={prefix}sandbox_worker_sessions.session_id)",
                vec![Parameter::Id(host), Parameter::Time(now)]).await?;
            "INSERT INTO {prefix}sandbox_worker_sessions (host_id,session_id,last_seen_at,expires_at,enforcement) \
             VALUES ($1,$2,$3,$4,$5) ON CONFLICT (host_id) DO NOTHING RETURNING session_id"
        };
        let mut parameters = vec![Parameter::Id(host), Parameter::Id(id), Parameter::Time(now), Parameter::Time(expires)];
        if session.is_none() {
            let guaranteed = if cfg!(windows) { "hard" } else { "watchdog" };
            parameters.push(Parameter::Text(guaranteed.into()));
        }
        let (mut tx, rows) = query(tx, sql, parameters).await?;
        if rows.is_empty() {
            return Err(ControlError::Invalid(if session.is_some() {
                format!("sandbox worker session for host {host} expired or was replaced")
            } else {
                format!("sandbox worker host {host} already has a live session")
            }));
        }
        if session.is_some() {
            (tx, _) = query(tx,"DELETE FROM {prefix}sandbox_worker_units WHERE session_id=$1",vec![Parameter::Id(id)]).await?;
        }
        let source = tx.json_rows("$2", &[("unit_id","text"),("kind","text"),("capacity_microunits","bigint"),("divisible","boolean"),("memory_bytes","bigint"),("live_free_bytes","bigint"),("attributes","jsonb")]);
        let sql = format!("INSERT INTO {{prefix}}sandbox_worker_units (session_id,unit_id,kind,capacity_microunits,divisible,memory_bytes,live_free_bytes,attributes) \
            SELECT $1,unit_id,kind,capacity_microunits,divisible,memory_bytes,live_free_bytes,attributes FROM {source}");
        for chunk in ControlTransaction::json_chunks(units.iter().map(|unit| serde_json::json!(unit)).collect()) {
            (tx, _) = query(tx, &sql, vec![Parameter::Id(id), Parameter::Json(chunk.into())]).await?;
        }
        Ok((tx, id))
    }).await
}
