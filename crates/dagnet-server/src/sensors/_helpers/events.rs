//! Read terminal runs in storage order so earlier occurrence times cannot lose an event.
use crate::sensors::{
    constants::RUN_EVENT,
    models::{AssetSensor, Direction, EventScope, Scanned},
};
use dagnet_store::store::{
    errors::ControlError,
    main::query::query,
    models::{ControlTransaction, Parameter},
};
use serde_json::{Value, json};

const PAGE: usize = 100;
const COMPLETED: &str = "completed";
const SUCCESS: &str = "success";
const FAILED: &str = "failed";
const FULL: &str = "full";

pub(crate) async fn scan(
    mut tx: ControlTransaction,
    scope: EventScope<'_>,
    sensor: &AssetSensor,
    (direction, limit): (Direction, usize),
) -> Result<(ControlTransaction, Scanned<Value>), ControlError> {
    let mut page = Scanned::default();
    let Some(condition) = &sensor.when else {
        return Ok((tx, page));
    };
    if condition["kind"] != RUN_EVENT {
        return Err(ControlError::Invalid(
            "Expected a run event condition".into(),
        ));
    }
    let kinds = condition["kinds"]
        .as_array()
        .ok_or_else(|| ControlError::Invalid("Expected run event kinds".into()))?;
    let job = condition["job"]
        .as_str()
        .ok_or_else(|| ControlError::Invalid("Expected run event job".into()))?;
    let (clause, position) = direction.page_clause("last_event_storage_id", 4);
    let rows;
    (tx,rows)=query(tx,&format!("SELECT run_id,status,ended_at,status_reason,last_event_storage_id FROM {{prefix}}runs WHERE location_id=$1 AND target=$2 AND job_key=$3 AND ended_at IS NOT NULL AND {clause} LIMIT {PAGE}"),vec![Parameter::Id(scope.location_id),Parameter::Text(scope.target.into()),Parameter::Text(job.into()),position]).await?;
    page.full = rows.len() == PAGE;
    for row in rows {
        page.last = row["last_event_storage_id"].as_i64();
        if !kinds
            .iter()
            .any(|kind| kind == COMPLETED || kind == &row["status"])
            || condition["scopes"]
                .as_array()
                .is_some_and(|scopes| !scopes.iter().any(|s| s == FULL))
        {
            continue;
        }
        let run_id = serde_json::from_value(row["run_id"].clone())
            .map_err(|e| ControlError::Invalid(e.to_string()))?;
        let nodes;
        (tx, nodes) = query(
            tx,
            "SELECT node_key,status FROM {prefix}run_nodes WHERE run_id=$1 ORDER BY node_key",
            vec![Parameter::Id(run_id)],
        )
        .await?;
        if let Some(keys) = condition["executed_successfully"].as_array() {
            let successful: std::collections::BTreeSet<_> = nodes
                .iter()
                .filter(|n| n["status"] == SUCCESS)
                .filter_map(|n| n["node_key"].as_str())
                .collect();
            if !keys
                .iter()
                .all(|key| key.as_str().is_some_and(|k| successful.contains(k)))
            {
                continue;
            }
        }
        let (checks, assets): (Vec<_>, Vec<_>) = nodes
            .iter()
            .filter(|n| n["status"] == FAILED)
            .filter_map(|n| n["node_key"].as_str())
            .partition(|key| key.starts_with("check:"));
        page.events.push(json!({"kind":"run","id":format!("run:{run_id}"),"occurred_at":row["ended_at"],"job":job,"run_id":run_id,"status":row["status"],"error":row["status_reason"],"failed_nodes":assets,"failed_checks":checks,"failed_node_count":assets.len(),"target":scope.target,"url":null}));
        if page.events.len() >= limit {
            break;
        }
    }
    Ok((tx, page))
}
