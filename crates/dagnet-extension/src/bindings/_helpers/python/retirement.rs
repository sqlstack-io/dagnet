//! Retire the whole name in the same writer order as publishing and queueing.
use crate::bindings::_helpers::python::store::log;
use dagnet_server::api::types::PublicationTargets;
use dagnet_store::store::errors::ControlError;
use dagnet_store::store::main::{query::query, read_records::read_records, write::write};
use dagnet_store::store::models::{ControlStore, Parameter};
use pyo3::prelude::{PyAnyMethods, Python};
use serde_json::Value;
use uuid::Uuid;

pub(super) async fn retire(
    store: &ControlStore,
    targets: &PublicationTargets,
    days: u16,
) -> Result<(), ControlError> {
    write(store, |tx| async move {
        let now = tx.now;
        let cutoff = now - chrono::Duration::days(i64::from(days));
        let (tx, _) = query(tx,
            "WITH activity AS (SELECT r.snapshot_id, MAX(r.ended_at) AS last_end FROM {prefix}runs r \
             JOIN {prefix}publications p ON r.snapshot_id=p.snapshot_id WHERE p.name<>'default' \
             AND p.retired_at IS NULL AND r.ended_at>$1 GROUP BY r.snapshot_id) \
             UPDATE {prefix}publications AS p SET last_run_at=a.last_end FROM activity a \
             WHERE p.snapshot_id=a.snapshot_id AND (p.last_run_at IS NULL OR p.last_run_at<a.last_end)",
            vec![Parameter::Time(cutoff)]).await?;
        let (tx, _) = query(
            tx,
            "WITH idle AS (SELECT p.location_id,p.target,p.name FROM {prefix}publications p \
             LEFT JOIN {prefix}runs r ON r.snapshot_id=p.snapshot_id \
             WHERE p.name<>'default' AND p.retired_at IS NULL \
             GROUP BY p.location_id,p.target,p.name \
             HAVING COUNT(*)=COUNT(p.completed_at) AND MAX(p.completed_at)<=$1 \
             AND MAX(p.requested_at)<=$1 AND COUNT(r.run_id)=COUNT(r.ended_at) \
             AND MAX(CASE WHEN r.status IN ('queued','launched','running','unresponsive') \
                 OR r.queued_at>$1 OR p.last_run_at>$1 THEN 1 ELSE 0 END)=0) \
             UPDATE {prefix}publications SET retired_at=$2 WHERE retired_at IS NULL \
             AND (location_id,target,name) IN (SELECT location_id,target,name FROM idle)",
            vec![Parameter::Time(cutoff), Parameter::Time(now)],
        )
        .await?;
        Ok((tx, ()))
    })
    .await?;
    let pending: Vec<Value> = read_records(store,
        "SELECT snapshot_id, target, name, source FROM {prefix}publications \
         WHERE retired_at IS NOT NULL AND cleaned_at IS NULL AND name<>'default' ORDER BY retired_at,snapshot_id",
        vec![]).await?;
    for row in pending {
        let id: Uuid = serde_json::from_value(row["snapshot_id"].clone())
            .map_err(|e| ControlError::Schema(e.to_string()))?;
        let Some(target) = row["target"].as_str().and_then(|key| targets.get(key)) else {
            log(&format!(
                "Retired snapshot {id}: skipped cleanup, target store not configured"
            ));
            continue;
        };
        let records: Vec<Value> = read_records(store,
            "SELECT r.requested_version,r.store_hash,r.node_name,r.digest FROM {prefix}node_results r \
             JOIN {prefix}publications p ON p.snapshot_id=r.snapshot_id AND p.target=r.target \
             AND p.location_id=r.location_id AND p.name=r.snapshot_name WHERE p.snapshot_id=$1 \
             AND r.status='built' AND r.node_type='asset' AND r.source_version=r.requested_version",
            vec![Parameter::Id(id)]).await?;
        if !records.is_empty() {
            let uri = target.objects.location().to_owned();
            let name = row["name"].as_str().unwrap_or_default().to_owned();
            let result = tokio::task::spawn_blocking(move || {
                Python::attach(|py| {
                    py.import("dagnet.janitor._helpers.retire_versions")?
                        .getattr("retire_versions")?
                        .call1(((uri, name, Value::Array(records).to_string()),))?
                        .extract::<usize>()
                })
            })
            .await?;
            match result {
                Ok(0) => (),
                Ok(count) => log(&format!(
                    "Retired snapshot {id}: skipped {count} output versions with missing or mismatched storage evidence"
                )),
                Err(_) => {
                    log(&format!(
                        "Retired snapshot {id}: output cleanup failed, will retry"
                    ));
                    continue;
                }
            }
        }
        let source = serde_json::from_value(row["source"].clone())
            .map_err(|e| ControlError::Schema(e.to_string()))?;
        match dagnet_server::run_output::main::retire_bundle::retire_bundle(
            store,
            &target.objects,
            &source,
        )
        .await
        {
            Ok(false) => continue,
            Ok(true) => (),
            Err(ControlError::Invalid(_)) => log(&format!(
                "Retired snapshot {id}: skipped unverifiable bundle"
            )),
            Err(ControlError::OutputStore(_)) => {
                log(&format!(
                    "Retired snapshot {id}: bundle cleanup failed, will retry"
                ));
                continue;
            }
            Err(error) => return Err(error),
        }
        write(store, |tx| async move {
            let now = tx.now;
            let (tx, _) = query(tx, "UPDATE {prefix}publications SET cleaned_at=$2 WHERE snapshot_id=$1 AND retired_at IS NOT NULL AND cleaned_at IS NULL", vec![Parameter::Id(id), Parameter::Time(now)]).await?;
            Ok((tx, ()))
        }).await?;
    }
    Ok(())
}
