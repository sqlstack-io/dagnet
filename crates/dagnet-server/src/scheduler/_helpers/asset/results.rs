//! Result requests run under the live claim. The worker supplies observations, never scope.
use crate::scheduler::_helpers::asset::{
    events::append,
    manual::{asset_nodes, bare_name, decode_asset_nodes},
};
use crate::scheduler::constants::{
    ASSET_KIND, GROUP_INPUTS, HISTORY_FIELDS, RESULT_CANDIDATES, RESULT_HASH_LEN, RESULT_PARENTS,
    RUNTIME_PART_LIMIT,
};
use crate::scheduler::models::AssetClaim;
use dagnet_store::results::{
    main::append_result::append_result,
    models::{ResultOrigin, ResultReceipt},
};
use dagnet_store::snapshots::constants::DEFAULT;
use dagnet_store::store::{
    errors::ControlError,
    main::query::query,
    models::{ControlTransaction, Parameter as P},
};
use serde_json::{Value, json};
use std::collections::BTreeSet;
use uuid::Uuid;

fn invalid() -> ControlError {
    ControlError::Invalid("Invalid result evidence".into())
}

fn hash(value: &Value) -> Result<String, ControlError> {
    let text = value.as_str().ok_or_else(invalid)?;
    if text.len() != RESULT_HASH_LEN || !text.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err(invalid());
    }
    Ok(text.into())
}

fn runtime_part(value: &Value) -> bool {
    let Some(s) = value.as_str() else {
        return false;
    };
    !s.is_empty()
        && s.len() <= RUNTIME_PART_LIMIT
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || b".-_+".contains(&b))
}

fn version(path: &str, name: &str, snapshot: &str) -> Result<Uuid, ControlError> {
    let (head, tail) = path.rsplit_once("/v=").ok_or_else(invalid)?;
    let id = Uuid::parse_str(tail).map_err(|_| invalid())?;
    if id.get_version() != Some(uuid::Version::SortRand)
        || id.to_string() != tail
        || !["artifacts", "transient"]
            .iter()
            .any(|kind| head == format!("snapshot={snapshot}/{kind}/{name}"))
    {
        return Err(invalid());
    }
    Ok(id)
}

impl AssetClaim {
    /// Concurrent members adopt the first live member's bindings for the entire group.
    pub(super) async fn group_inputs(
        &self,
        tx: ControlTransaction,
        proposal: Option<&Value>,
    ) -> Result<(ControlTransaction, Value), ControlError> {
        let run = &self.request;
        let parent = run.parent_run_id.ok_or_else(invalid)?;
        let lock = if tx.is_postgres() && proposal.is_some() {
            " FOR UPDATE"
        } else {
            ""
        };
        let (tx, rows) = query(tx, &format!(
            "SELECT request_json FROM {{prefix}}runs WHERE run_id=$1 AND location_id=$2 AND target=$3 AND kind='group'{lock}"),
            vec![P::Id(parent), P::Id(run.location_id), P::Text(run.target.clone())]).await?;
        let mut request = rows.first().ok_or_else(invalid)?["request_json"].clone();
        let generation = run.snapshot_id.to_string();
        if let Some(pins) = request[GROUP_INPUTS].get(&generation) {
            return Ok((tx, pins.clone()));
        }
        let selected: BTreeSet<String> =
            serde_json::from_value(request["selection"].clone()).map_err(|_| invalid())?;
        let (tx, nodes) = asset_nodes(tx, run.snapshot_id).await?;
        let outside: BTreeSet<String> = nodes
            .into_iter()
            .filter(|node| selected.contains(&node.key))
            .flat_map(|node| node.depends_on)
            .filter(|key| !selected.contains(key))
            .collect();
        let Some(pins) = proposal else {
            return Ok((tx, json!(outside)));
        };
        let inputs = pins.as_object().ok_or_else(invalid)?;
        if outside.is_empty() || inputs.len() != outside.len() {
            return Err(invalid());
        }
        for key in outside {
            let path = inputs.get(&key).ok_or_else(invalid)?;
            if !path.is_null() {
                version(
                    path.as_str().ok_or_else(invalid)?,
                    &bare_name(&key),
                    DEFAULT,
                )?;
            }
        }
        request[GROUP_INPUTS][generation] = pins.clone();
        let (tx, _) = query(
            tx,
            "UPDATE {prefix}runs SET request_json=$2 WHERE run_id=$1",
            vec![P::Id(parent), P::Json(request)],
        )
        .await?;
        Ok((tx, pins.clone()))
    }

    pub(super) async fn evidence(
        &self,
        tx: ControlTransaction,
        key: &str,
        operation: &str,
        body: &Value,
    ) -> Result<(ControlTransaction, Value), ControlError> {
        let run = &self.request;
        if operation == GROUP_INPUTS {
            return self.group_inputs(tx, Some(body)).await;
        }
        let store = hash(&body["store_hash"])?;
        let name = key
            .strip_prefix("asset:")
            .filter(|_| run.write_set.contains(key))
            .ok_or_else(invalid)?;
        let snapshot = run.snapshot.as_deref().unwrap_or("default");
        if operation == RESULT_CANDIDATES {
            if !run.reuse && run.settings.get("reuse") != Some(&Value::Bool(true)) {
                return Err(invalid());
            }
            return self.candidates(tx, name, body).await;
        }
        let column = tx.hex_column("d.body");
        let (mut tx,rows)=query(tx,&format!("SELECT n.node_key,n.node_kind,n.node_hash,{column} AS body,r.claimed_at FROM {{prefix}}snapshot_nodes n JOIN {{prefix}}node_definitions d ON d.node_hash=n.node_hash JOIN {{prefix}}runs r ON r.snapshot_id=n.snapshot_id WHERE r.run_id=$1 AND n.node_key=$2 AND n.node_kind='asset' AND r.cancel_requested_at IS NULL"),vec![P::Id(run.run_id),P::Text(key.into())]).await?;
        let artifact = Self::artifact_version(
            self.claim_id,
            &rows.first().ok_or_else(invalid)?["claimed_at"],
        )?;
        let node = decode_asset_nodes(rows)?.pop().ok_or_else(invalid)?;
        let parents: BTreeSet<_> = node.depends_on.iter().map(|s| bare_name(s)).collect();
        if operation == RESULT_PARENTS {
            let mut identities = json!({});
            for (parent, input) in body["parents"].as_object().ok_or_else(invalid)? {
                if !parents.contains(parent.as_str()) {
                    return Err(invalid());
                }
                let path = input["version"].as_str().ok_or_else(invalid)?;
                version(path, parent, snapshot)?;
                let rows;
                (tx,rows)=query(tx,"SELECT f.version_hash,r.committed_at FROM {prefix}node_results r JOIN {prefix}fingerprints f USING(execution_id) WHERE r.location_id=$1 AND r.target=$2 AND r.store_hash=$3 AND r.requested_version=$4 AND r.digest=$5 AND r.status='built' AND r.node_name=$6 AND r.snapshot_name=$7",vec![P::Id(run.location_id),P::Text(run.target.clone()),P::Text(store.clone()),P::Text(path.into()),P::Text(hash(&input["digest"])?),P::Text(parent.clone()),P::Text(snapshot.into())]).await?;
                if let Some(row) = rows.first() {
                    identities[parent] = json!(row);
                }
            }
            return Ok((tx, identities));
        }
        let execution = Uuid::new_v5(&self.claim_id, format!("node_result:{key}").as_bytes());
        let mut data = body.clone();
        for (field,value) in json!({"execution_id":execution,"run_id":run.run_id,"location_id":run.location_id,"target":run.target,"snapshot_id":run.snapshot_id,"snapshot_name":snapshot,"node_type":"asset","node_name":name,"partition_key":"[]","item_key":null}).as_object().ok_or_else(invalid)?{
            data[field]=value.clone();
        }
        let mut receipt: ResultReceipt = serde_json::from_value(data).map_err(|_| invalid())?;
        if version(&receipt.requested_version, name, snapshot)? != artifact {
            return Err(invalid());
        }
        hash(&body["digest"])?;
        if receipt.cache_key.is_some() {
            hash(&body["cache_key"])?;
        }
        let (outcome, reason) = self.result_origin(&receipt, body)?;
        receipt.reason = reason.into();
        let (tx, receipt) = self.bind_reads(tx, receipt, &parents).await?;
        let (tx, created) = append_result(tx, &receipt).await?;
        let (tx, rows) = query(
            tx,
            "SELECT source_run_id,source_version FROM {prefix}node_results WHERE execution_id=$1",
            vec![P::Id(execution)],
        )
        .await?;
        let source = rows.first().ok_or_else(invalid)?;
        let inputs: std::collections::BTreeMap<_, _> = receipt
            .inputs
            .iter()
            .map(|(key, read)| (key, read.source_run_id))
            .collect();
        let answer = json!({"source_run_id": source["source_run_id"], "inputs": inputs});
        if !created {
            return Ok((tx, answer));
        }
        let change = json!({"kind":"node_result","node_key":key,"outcome":outcome,"source_run_id":source["source_run_id"],"version":source["source_version"],"committed_at":receipt.committed_at,"reuse_reason":receipt.reason,"inputs":receipt.inputs});
        let event = json!({"change":{"run_id":run.run_id,"event_id":execution,"claim_id":self.claim_id,"change":change}});
        let (tx, _) = append(tx, vec![((run.run_id, execution), "node_result", event)]).await?;
        Ok((tx, answer))
    }

    fn result_origin(
        &self,
        receipt: &ResultReceipt,
        body: &Value,
    ) -> Result<(&'static str, &'static str), ControlError> {
        let run = &self.request;
        let outcome = match &receipt.outcome {
            ResultOrigin::Built {
                definition_json,
                metadata_json,
                ..
            } => {
                hash(&body["outcome"]["definition_hash"])?;
                if !body["outcome"]["version_hash"].is_null() {
                    hash(&body["outcome"]["version_hash"])?;
                }
                for field in ["source_hash", "decorator_hash"] {
                    hash(&definition_json[field])?;
                }
                for field in ["python_hash", "config_hash", "local_hash"] {
                    hash(&metadata_json[field])?;
                }
                let runtime = metadata_json["runtime"].as_array().ok_or_else(invalid)?;
                if !matches!(definition_json.as_object().map(|x| x.len()), Some(2))
                    || !matches!(metadata_json.as_object().map(|x| x.len()), Some(4))
                    || !matches!(runtime.as_slice(), [_, _, _])
                    || !runtime.iter().all(runtime_part)
                {
                    return Err(invalid());
                }
                ("built", "build")
            }
            ResultOrigin::Reused { .. }
                if run.reuse || run.settings.get("reuse") == Some(&Value::Bool(true)) =>
            {
                ("reused", if run.reuse { "--reuse" } else { "job" })
            }
            _ => return Err(invalid()),
        };
        Ok(outcome)
    }

    async fn bind_reads(
        &self,
        mut tx: ControlTransaction,
        mut receipt: ResultReceipt,
        parents: &BTreeSet<String>,
    ) -> Result<(ControlTransaction, ResultReceipt), ControlError> {
        let run = &self.request;
        let store = &receipt.store_hash;
        let snapshot = receipt.snapshot_name.as_str();
        for (request, input) in &mut receipt.inputs {
            let parent = &input.input_name;
            if !parents.contains(parent.as_str()) || input.input_kind != ASSET_KIND {
                return Err(invalid());
            }
            let path = input.input_version.as_deref().ok_or_else(invalid)?;
            version(path, parent, snapshot).or_else(|_| version(path, parent, "default"))?;
            let evidence = &input.evidence_json;
            let fields = evidence.as_object().ok_or_else(invalid)?.len();
            match input.read_mode.as_str() {
                "payload" | "version" if request == parent && fields == 1 => {
                    chrono::DateTime::parse_from_rfc3339(
                        evidence["committed_at"].as_str().ok_or_else(invalid)?,
                    )
                    .map_err(|_| invalid())?;
                }
                "history" if fields == HISTORY_FIELDS => {
                    let limit = evidence["limit"]
                        .as_u64()
                        .filter(|n| *n > 0)
                        .ok_or_else(invalid)?;
                    let pinned = u8::from(evidence["pinned"].as_bool().ok_or_else(invalid)?);
                    if request != &format!("{parent}:history:{limit}:{pinned}")
                        || evidence["count"]
                            .as_u64()
                            .is_none_or(|n| n == 0 || n > limit)
                    {
                        return Err(invalid());
                    }
                    hash(&evidence["sequence"])?;
                }
                _ => return Err(invalid()),
            }
            let rows;
            (tx,rows)=query(tx,"SELECT run_id FROM {prefix}node_results WHERE location_id=$1 AND target=$2 AND store_hash=$3 AND requested_version=$4 AND digest=$5 AND status='built' AND node_name=$6",vec![P::Id(run.location_id),P::Text(run.target.clone()),P::Text(store.clone()),P::Text(path.into()),P::Text(hash(&json!(input.digest))?),P::Text(parent.clone())]).await?;
            input.source_run_id = rows
                .first()
                .map(|row| serde_json::from_value(row["run_id"].clone()))
                .transpose()
                .map_err(|_| invalid())?;
        }
        Ok((tx, receipt))
    }

    async fn candidates(
        &self,
        mut tx: ControlTransaction,
        name: &str,
        body: &Value,
    ) -> Result<(ControlTransaction, Value), ControlError> {
        let run = &self.request;
        let snapshot = run.snapshot.as_deref().unwrap_or("default");
        let mut candidates: Vec<Value> = Vec::new();
        for scope in [snapshot, "default"] {
            let rows;
            (tx,rows)=query(tx,"SELECT r.execution_id,r.source_version,r.digest,r.committed_at FROM {prefix}node_results r JOIN {prefix}fingerprints f USING(execution_id) WHERE r.location_id=$1 AND r.target=$2 AND r.store_hash=$3 AND r.snapshot_name=$4 AND r.cache_key=$5 AND f.version_hash=$6 AND r.status='built' AND r.node_type='asset' AND r.node_name=$7 AND r.partition_key='[]' AND r.item_key IS NULL ORDER BY r.committed_at DESC,r.execution_id DESC LIMIT 1",vec![P::Id(run.location_id),P::Text(run.target.clone()),P::Text(hash(&body["store_hash"])?),P::Text(scope.into()),P::Text(hash(&body["cache_key"])?),P::Text(hash(&body["graph"])?),P::Text(name.into())]).await?;
            if let Some(row) = rows.first() {
                let reads;
                (tx,reads)=query(tx,"SELECT request_key,input_kind,input_name,input_version,input_count,read_mode,digest,evidence_json FROM {prefix}consumption WHERE execution_id=$1 AND phase='committed' AND version_hash=$2",vec![P::Id(serde_json::from_value(row["execution_id"].clone()).map_err(|_|invalid())?),P::Text(hash(&body["graph"])?)]).await?;
                let mut candidate = json!(row);
                candidate["reads"] = json!(reads);
                candidates.push(candidate);
            }
            if scope == DEFAULT {
                break;
            }
        }
        Ok((tx, json!(candidates)))
    }
}
