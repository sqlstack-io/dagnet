//! Append the entire decision under the caller's writer lock, after checking the claim.
use crate::results::models::{ResultOrigin, ResultReceipt};
use crate::store::errors::ControlError;
use crate::store::main::query::query;
use crate::store::models::{ControlTransaction, Parameter as P};
use serde_json::{Value, json};
use uuid::Uuid;

pub(crate) fn receipt_id(result: &ResultReceipt) -> Uuid {
    let mut canonical = json!(result);
    canonical.sort_all_objects();
    Uuid::new_v5(&result.execution_id, canonical.to_string().as_bytes())
}

pub(crate) async fn record(
    tx: ControlTransaction,
    result: &ResultReceipt,
    event: Uuid,
) -> Result<(ControlTransaction, Option<String>), ControlError> {
    let id = result.execution_id;
    let (tx, status, source, run, version, hash) = match &result.outcome {
        ResultOrigin::Built { version_hash, .. } => {
            if version_hash.is_none() && result.cache_key.is_some() {
                return Err(ControlError::Invalid(
                    "unknown graph identity cannot seed reuse".into(),
                ));
            }
            (
                tx,
                "built",
                id,
                result.run_id,
                result.requested_version.clone(),
                version_hash.clone(),
            )
        }
        ResultOrigin::Reused {
            source_execution_id,
        } => {
            let (tx, rows) = query(tx, "SELECT r.run_id,r.source_version,f.version_hash FROM {prefix}node_results r \
                JOIN {prefix}fingerprints f USING(execution_id) WHERE r.execution_id=$1 AND r.status='built' \
                AND r.location_id IS NOT DISTINCT FROM $2 AND r.target=$3 AND r.store_hash=$4 \
                AND r.snapshot_name IN ($5,'default') AND r.node_type=$6 AND r.node_name=$7 \
                AND r.partition_key=$8 AND r.item_key IS NOT DISTINCT FROM $9 AND r.cache_key=$10 \
                AND r.digest=$11 AND r.committed_at=$12 AND f.version_hash IS NOT NULL",
                vec![P::Id(*source_execution_id),P::OptionalId(result.location_id),P::Text(result.target.clone()),P::Text(result.store_hash.clone()),P::Text(result.snapshot_name.clone()),P::Text(result.node_type.clone()),P::Text(result.node_name.clone()),P::Text(result.partition_key.clone()),P::OptionalText(result.item_key.clone()),P::OptionalText(result.cache_key.clone()),P::Text(result.digest.clone()),P::Time(result.committed_at)]).await?;
            let row = rows.first().ok_or_else(|| {
                ControlError::Invalid("no matching producer in result scope".into())
            })?;
            let (run, version, hash): (Uuid, String, String) = serde_json::from_value(json!([
                row["run_id"],
                row["source_version"],
                row["version_hash"]
            ]))
            .map_err(|e| ControlError::Invalid(e.to_string()))?;
            (tx, "reused", *source_execution_id, run, version, Some(hash))
        }
    };
    let now = tx.now;
    let (mut tx, _) = query(tx, "INSERT INTO {prefix}node_results (event_id,execution_id,run_id,location_id,target,store_hash,snapshot_id,snapshot_name,\
        node_type,node_name,partition_key,item_key,status,materialized,requested_version,source_version,source_run_id,source_execution_id,committed_at,digest,cache_key,reason,ts) \
        VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12,$13,$14,$15,$16,$17,$18,$19,$20,$21,$22,$23)",
        vec![P::Id(event),P::Id(id),P::Id(result.run_id),P::OptionalId(result.location_id),P::Text(result.target.clone()),P::Text(result.store_hash.clone()),P::OptionalId(result.snapshot_id),P::Text(result.snapshot_name.clone()),P::Text(result.node_type.clone()),P::Text(result.node_name.clone()),P::Text(result.partition_key.clone()),P::OptionalText(result.item_key.clone()),P::Text(status.into()),P::Boolean(result.materialized),P::Text(result.requested_version.clone()),P::Text(version),P::Id(run),P::Id(source),P::Time(result.committed_at),P::Text(result.digest.clone()),P::OptionalText(result.cache_key.clone()),P::Text(result.reason.clone()),P::Time(now)]).await?;
    if let ResultOrigin::Built {
        definition_hash,
        definition_json,
        metadata_json,
        ..
    } = &result.outcome
    {
        (tx, _) = query(tx,"INSERT INTO {prefix}fingerprints (event_id,execution_id,definition_hash,version_hash,definition_json,metadata_json,ts) VALUES ($1,$2,$3,$4,$5,$6,$7)",vec![P::Id(Uuid::new_v5(&event,b"fingerprint")),P::Id(id),P::Text(definition_hash.clone()),P::OptionalText(hash.clone()),P::Json(definition_json.clone()),P::Json(metadata_json.clone()),P::Time(now)]).await?;
    }
    Ok((tx, hash))
}

pub(crate) async fn consumption(
    mut tx: ControlTransaction,
    result: &ResultReceipt,
    (event, hash): (Uuid, Option<String>),
) -> Result<ControlTransaction, ControlError> {
    let now = tx.now;
    let id = result.execution_id;
    let mut reads = Vec::with_capacity(result.inputs.len());
    for (key, input) in &result.inputs {
        let mut row = json!(input);
        row["request_key"] = json!(key);
        reads.push(row);
    }
    if reads.is_empty() {
        reads.push(json!({"request_key":"", "evidence_json":{}}));
    }
    for row in &mut reads {
        row["event_id"] = json!(Uuid::new_v5(
            &event,
            format!("read:{}", row["request_key"]).as_bytes()
        ));
        row["evidence_json"] = tx.json_cell(P::Json(row["evidence_json"].take()));
    }
    let rows = tx.json_rows(
        "$1",
        &[
            ("event_id", "UUID"),
            ("request_key", "TEXT"),
            ("input_kind", "TEXT"),
            ("input_name", "TEXT"),
            ("input_version", "TEXT"),
            ("source_run_id", "UUID"),
            ("read_mode", "TEXT"),
            ("digest", "TEXT"),
            ("evidence_json", "JSONB"),
        ],
    );
    let sql = format!(
        "INSERT INTO {{prefix}}consumption (event_id,execution_id,phase,version_hash,input_count,request_key,input_kind,input_name,input_version,source_run_id,read_mode,digest,evidence_json,recorded_at) \
        SELECT j.event_id,$2,$3,$4,$5,j.request_key,j.input_kind,j.input_name,j.input_version,j.source_run_id,j.read_mode,j.digest,j.evidence_json,$6 FROM {rows}"
    );
    let phase = match result.outcome {
        ResultOrigin::Built { .. } => "committed",
        ResultOrigin::Reused { .. } => "bound",
    };
    for chunk in ControlTransaction::json_chunks(reads) {
        (tx, _) = query(
            tx,
            &sql,
            vec![
                P::Text(Value::Array(chunk).to_string()),
                P::Id(id),
                P::Text(phase.into()),
                P::OptionalText(hash.clone()),
                P::Integer(result.inputs.len() as i64),
                P::Time(now),
            ],
        )
        .await?;
    }
    Ok(tx)
}
