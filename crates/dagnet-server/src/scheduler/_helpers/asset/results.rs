//! Result requests run under the live claim. The worker supplies observations, never scope.
use crate::scheduler::_helpers::asset::{
    events::append,
    manual::{asset_nodes, bare_name, decode_asset_nodes},
};
use crate::scheduler::constants::{
    ASSET_KIND, CLAIM_ITEM, EXPAND_ITEMS, GROUP_INPUTS, HISTORY_FIELDS, ITEM_CANDIDATES,
    ITEM_INDEX, PAYLOAD_READ, RECORD_ITEM, RESULT_CANDIDATES, RESULT_HASH_LEN, RESULT_PARENTS,
    RUNTIME_PART_LIMIT,
};
use crate::scheduler::models::{AssetClaim, AssetNode, ReportProgress};
use dagnet_core::digest::main::sha256_hex::sha256_hex;
use dagnet_store::results::{
    main::{
        append_result::append_result, claim_item::claim_item, finish_item::finish_item,
        require_item::require_item,
    },
    models::{ItemClaim, ResultOrigin, ResultReceipt},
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

impl ReportProgress {
    pub(crate) fn bind_launch(&mut self, payload: &Value) {
        self.bind_pins(&payload["run"]["member_versions"]);
        self.bind_pins(&payload["run"][GROUP_INPUTS]);
    }

    pub(super) fn bind_pins(&mut self, pins: &Value) {
        if let Some(bound) = pins.as_object() {
            self.pins.extend(bound.clone());
        } else if let Some(pending) = pins.as_array() {
            for key in pending.iter().filter_map(Value::as_str) {
                self.pins.insert(key.to_owned(), Value::Null);
            }
        }
    }

    fn check_reads(&self, key: &str, receipt: &ResultReceipt) -> Result<(), ControlError> {
        for read in receipt.inputs.values() {
            if let Some(pin) = self.pins.get(&format!("asset:{}", read.input_name))
                && (pin.is_null() || pin.as_str() != read.input_version.as_deref())
            {
                return Err(invalid());
            }
        }
        let ResultOrigin::Reused {
            source_execution_id,
        } = &receipt.outcome
        else {
            return Ok(());
        };
        let reads = self
            .offered
            .get(key)
            .and_then(Value::as_array)
            .and_then(|offers| {
                offers
                    .iter()
                    .find(|offer| offer["execution_id"] == source_execution_id.to_string())
            })
            .and_then(|offer| offer["reads"].as_array())
            .ok_or_else(invalid)?;
        let count = receipt.inputs.len();
        if reads.len() != count.max(1) {
            return Err(invalid());
        }
        for row in reads {
            let request = row["request_key"].as_str().ok_or_else(invalid)?;
            if row["input_count"] != count || request.is_empty() != (count == 0) {
                return Err(invalid());
            }
            if count == 0 {
                continue;
            }
            let input = receipt.inputs.get(request).ok_or_else(invalid)?;
            if row["input_name"] != input.input_name
                || row["input_kind"] != input.input_kind
                || row["read_mode"] != input.read_mode
                || row["digest"].as_str() != input.digest.as_deref()
            {
                return Err(invalid());
            }
            if input.read_mode != PAYLOAD_READ
                && (row["input_version"].as_str() != input.input_version.as_deref()
                    || row["evidence_json"] != input.evidence_json)
            {
                return Err(invalid());
            }
        }
        Ok(())
    }
}

impl AssetClaim {
    /// Derive the index twice: once for staging and again in the acceptance transaction.
    async fn winner_index(
        &self,
        tx: ControlTransaction,
        node: &AssetNode,
        mapping: &Value,
    ) -> Result<(ControlTransaction, Value), ControlError> {
        let keys = mapping["keys"].as_array().ok_or_else(invalid)?;
        let run = &self.request;
        let (tx, rows) = query(tx, "SELECT r.item_key,r.source_version,r.digest FROM {prefix}node_results r \
            JOIN {prefix}node_attempts a ON a.run_id=r.run_id AND a.node_key=$2 || '[' || r.item_key || ']' \
            AND a.event_kind='finish' AND a.outcome='success' \
            WHERE r.run_id=$1 AND r.node_name=$3 AND r.store_hash=$4 AND r.item_key IS NOT NULL",
            vec![P::Id(run.run_id),P::Text(node.key.clone()),P::Text(bare_name(&node.key)),P::Text(hash(&mapping["store_hash"])?)]).await?;
        if rows.len() != keys.len() {
            return Err(invalid());
        }
        let mut winners = serde_json::Map::new();
        for row in rows {
            let item = row["item_key"].as_str().ok_or_else(invalid)?;
            winners.insert(item.into(), json!([row["source_version"], row["digest"]]));
        }
        let mut ordered: Vec<Value> = Vec::with_capacity(keys.len());
        for key in keys {
            ordered.push(
                winners
                    .remove(key.as_str().ok_or_else(invalid)?)
                    .ok_or_else(invalid)?,
            );
        }
        let bytes = serde_json::to_string(&ordered).map_err(|_| invalid())?;
        let digest = sha256_hex(bytes.as_bytes());
        let descriptor = format!(
            r#"["item-results-v1", false, [{{"name": "items.json", "sha256": "{digest}", "size": {}}}]]"#,
            bytes.len()
        );
        Ok((
            tx,
            json!({"index":bytes,"digest":sha256_hex(descriptor.as_bytes())}),
        ))
    }

    /// Only the ordered keys and limit cross the boundary. The other digest commits to the arguments.
    async fn expand_items(
        &self,
        tx: ControlTransaction,
        node: &AssetNode,
        body: &Value,
        progress: &ReportProgress,
    ) -> Result<(ControlTransaction, Value), ControlError> {
        let run = &self.request;
        let producer = node
            .runtime_producer
            .as_ref()
            .filter(|p| node.depends_on.contains(p))
            .ok_or_else(invalid)?;
        let name = producer.strip_prefix("asset:").ok_or_else(invalid)?;
        let path = body["version"].as_str().ok_or_else(invalid)?;
        let scope = run.snapshot.as_deref().unwrap_or(DEFAULT);
        match progress.pins.get(producer) {
            Some(pin) if pin == path => (),
            Some(_) => return Err(invalid()),
            None if run.write_set.contains(producer) => return Err(invalid()),
            None => {
                version(path, name, scope)?;
            }
        }
        let keys: Vec<String> =
            serde_json::from_value(body["keys"].clone()).map_err(|_| invalid())?;
        let limit: Option<i64> =
            serde_json::from_value(body["max_parallel"].clone()).map_err(|_| invalid())?;
        if limit.is_some_and(|n| n < 1) {
            return Err(invalid());
        }
        let mut seen: BTreeSet<&str> = BTreeSet::new();
        for key in &keys {
            if key.is_empty()
                || key.starts_with('.')
                || key.ends_with('.')
                || !seen.insert(key)
                || !key
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b"_.-".contains(&b))
            {
                return Err(invalid());
            }
        }
        let mapping = sha256_hex(&serde_json::to_vec(&(&keys, limit)).map_err(|_| invalid())?);
        let content = hash(&body["content_digest"])?;
        let digest = sha256_hex(format!("{content}\n{mapping}").as_bytes());
        let (tx, rows) = query(tx, "SELECT execution_id FROM {prefix}node_results WHERE location_id=$1 AND target=$2 AND store_hash=$3 AND requested_version=$4 AND node_name=$5 AND digest=$6 AND status='built' AND item_key IS NULL",
            vec![P::Id(run.location_id),P::Text(run.target.clone()),P::Text(hash(&body["store_hash"])?),P::Text(path.into()),P::Text(name.into()),P::Text(digest)]).await?;
        if rows.len() != 1 {
            return Err(invalid());
        }
        let nodes: Vec<_> = keys
            .iter()
            .map(|key| json!({"node_key":format!("{}[{key}]",node.key)}))
            .collect();
        let items = tx.json_rows("$2", &[("node_key", "TEXT")]);
        let (tx, _) = query(tx,&format!("INSERT INTO {{prefix}}run_nodes(run_id,node_key,status,writes) SELECT $1,j.node_key,'pending',FALSE FROM {items} WHERE TRUE ON CONFLICT DO NOTHING"), vec![P::Id(run.run_id),P::Json(nodes.into())]).await?;
        if keys.is_empty() {
            return self.winner_index(tx, node, body).await;
        }
        Ok((tx, json!({"count":keys.len(),"max_parallel":limit})))
    }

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
        (key, operation): (&str, &str),
        body: &Value,
        (progress, session): (&ReportProgress, Option<Uuid>),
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
        let column = tx.hex_column("d.body");
        let (tx,rows)=query(tx,&format!("SELECT n.node_key,n.node_kind,n.node_hash,{column} AS body,r.claimed_at FROM {{prefix}}snapshot_nodes n JOIN {{prefix}}node_definitions d ON d.node_hash=n.node_hash JOIN {{prefix}}runs r ON r.snapshot_id=n.snapshot_id WHERE r.run_id=$1 AND n.node_key=$2 AND n.node_kind='asset' AND r.cancel_requested_at IS NULL"),vec![P::Id(run.run_id),P::Text(key.into())]).await?;
        let artifact = Self::artifact_version(
            self.claim_id,
            &rows.first().ok_or_else(invalid)?["claimed_at"],
        )?;
        let node = decode_asset_nodes(rows)?.pop().ok_or_else(invalid)?;
        if operation == EXPAND_ITEMS {
            return self.expand_items(tx, &node, body, progress).await;
        }
        let mut tx = tx;
        let mut claim = None;
        let mut item = None;
        if matches!(
            operation,
            CLAIM_ITEM | ITEM_CANDIDATES | RECORD_ITEM | ITEM_INDEX
        ) {
            let mapping = progress.mappings.get(key).ok_or_else(invalid)?;
            if mapping["store_hash"] != store {
                return Err(invalid());
            }
            if operation == ITEM_INDEX {
                return self.winner_index(tx, &node, mapping).await;
            }
            let id = body["item_key"].as_str().ok_or_else(invalid)?;
            if !mapping["keys"]
                .as_array()
                .ok_or_else(invalid)?
                .contains(&body["item_key"])
            {
                return Err(invalid());
            }
            let expanded = format!("{key}[{id}]");
            let worker = session.ok_or_else(invalid)?;
            if operation == CLAIM_ITEM {
                let expires = tx.now + chrono::TimeDelta::hours(24);
                let (tx, owner) = claim_item(
                    tx,
                    (run.run_id, &expanded),
                    (worker, expires),
                    mapping["max_parallel"].as_i64().unwrap_or(i64::MAX),
                )
                .await?;
                let owner = owner.ok_or_else(invalid)?;
                if node.resources.is_some() {
                    return Ok((tx, json!({"claim":owner.claim_id})));
                }
                let now = tx.now;
                let (tx,_)=query(tx,"UPDATE {prefix}run_nodes SET status='running',started_at=$3 WHERE run_id=$1 AND node_key=$2",vec![P::Id(run.run_id),P::Text(expanded),P::Time(now)]).await?;
                return Ok((tx, json!({"claim":owner.claim_id})));
            }
            let current = ItemClaim {
                run_id: run.run_id,
                node_key: expanded,
                claim_id: serde_json::from_value(body["claim"].clone()).map_err(|_| invalid())?,
                worker_session_id: worker,
            };
            tx = require_item(tx, &current).await?;
            claim = Some(current);
            item = Some(id);
        }
        if matches!(operation, RESULT_CANDIDATES | ITEM_CANDIDATES) {
            if !node.cache || (!run.reuse && run.settings.get("reuse") != Some(&Value::Bool(true)))
            {
                return Err(invalid());
            }
            return self.candidates(tx, name, body, item).await;
        }
        let parents: BTreeSet<_> = node.depends_on.iter().map(|s| bare_name(s)).collect();
        if operation == RESULT_PARENTS {
            let mut requests: Vec<Value> = Vec::new();
            for (parent, input) in body["parents"].as_object().ok_or_else(invalid)? {
                if !parents.contains(parent.as_str()) {
                    return Err(invalid());
                }
                let path = input["version"].as_str().ok_or_else(invalid)?;
                version(path, parent, snapshot)?;
                requests.push(json!({"request_key":parent,"name":parent,"path":path,"digest":hash(&input["digest"])? ,"scope":snapshot}));
            }
            let (tx, rows) = self.publications(tx, store, requests).await?;
            let mut identities = json!({});
            for row in rows {
                let parent = row["request_key"].as_str().ok_or_else(invalid)?;
                identities[parent] =
                    json!({"version_hash":row["version_hash"],"committed_at":row["committed_at"]});
            }
            return Ok((tx, identities));
        }
        self.record_evidence(tx, (&node, artifact), body, (progress, claim.as_ref()))
            .await
    }

    async fn record_evidence(
        &self,
        tx: ControlTransaction,
        (node, artifact): (&AssetNode, Uuid),
        body: &Value,
        (progress, claim): (&ReportProgress, Option<&ItemClaim>),
    ) -> Result<(ControlTransaction, Value), ControlError> {
        let run = &self.request;
        let key = node.key.as_str();
        let name = bare_name(key);
        let parents: BTreeSet<_> = node.depends_on.iter().map(|s| bare_name(s)).collect();
        let snapshot = run.snapshot.as_deref().unwrap_or(DEFAULT);
        let item = claim.and_then(|_| body["item_key"].as_str());
        let decision = claim.as_ref().map_or(key, |c| c.node_key.as_str());
        let execution = Uuid::new_v5(&self.claim_id, format!("node_result:{decision}").as_bytes());
        let mut data = body.clone();
        if claim.is_some() {
            data.as_object_mut().ok_or_else(invalid)?.remove("claim");
        }
        for (field,value) in json!({"execution_id":execution,"run_id":run.run_id,"location_id":run.location_id,"target":run.target,"snapshot_id":run.snapshot_id,"snapshot_name":snapshot,"node_type":"asset","node_name":name,"partition_key":"[]","item_key":item}).as_object().ok_or_else(invalid)?{
            data[field]=value.clone();
        }
        let mut receipt: ResultReceipt = serde_json::from_value(data).map_err(|_| invalid())?;
        let path = if let (Some(current), Some(id)) = (&claim, item) {
            receipt
                .requested_version
                .strip_suffix(&format!("/item={id}/claim={}", current.claim_id))
                .ok_or_else(invalid)?
        } else {
            &receipt.requested_version
        };
        if version(path, &name, snapshot)? != artifact {
            return Err(invalid());
        }
        hash(&body["digest"])?;
        if receipt.cache_key.is_some() {
            if !node.cache {
                return Err(invalid());
            }
            hash(&body["cache_key"])?;
        }
        progress.check_reads(decision, &receipt)?;
        let (outcome, reason) = self.result_origin(&receipt, body)?;
        receipt.reason = reason.into();
        let tx = if let Some(producer) = &node.runtime_producer
            && (claim.is_some() || matches!(receipt.outcome, ResultOrigin::Built { .. }))
        {
            let mapping = progress.mappings.get(key).ok_or_else(invalid)?;
            let input = receipt
                .inputs
                .get(&bare_name(producer))
                .ok_or_else(invalid)?;
            if mapping["version"].as_str() != input.input_version.as_deref()
                || mapping["store_hash"] != receipt.store_hash
            {
                return Err(invalid());
            }
            if let Some(current) = claim {
                if node.resources.is_some()
                    && matches!(receipt.outcome, ResultOrigin::Built { .. })
                    && progress.seen.released.get(&current.node_key)
                        != Some(&crate::runs::models::RunOutcome::Success)
                {
                    return Err(invalid());
                }
                let tx = finish_item(tx, current, true).await?;
                let now = tx.now;
                query(tx,"UPDATE {prefix}run_nodes SET status='success',ended_at=$3 WHERE run_id=$1 AND node_key=$2",vec![P::Id(run.run_id),P::Text(current.node_key.clone()),P::Time(now)]).await?.0
            } else {
                let (tx, expected) = self.winner_index(tx, node, mapping).await?;
                if expected["digest"] != receipt.digest {
                    return Err(invalid());
                }
                tx
            }
        } else {
            tx
        };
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
        let answer = json!({"source_run_id": source["source_run_id"], "source_version":source["source_version"], "inputs": inputs});
        if !created {
            return Ok((tx, answer));
        }
        let change = json!({"kind":"node_result","node_key":decision,"outcome":outcome,"source_run_id":source["source_run_id"],"version":source["source_version"],"committed_at":receipt.committed_at,"reuse_reason":receipt.reason,"inputs":receipt.inputs});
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

    async fn publications(
        &self,
        tx: ControlTransaction,
        store: String,
        requests: Vec<Value>,
    ) -> Result<(ControlTransaction, Vec<dagnet_store::store::types::Row>), ControlError> {
        if requests.is_empty() {
            return Ok((tx, Vec::new()));
        }
        let run = &self.request;
        let inputs = tx.json_rows(
            "$4",
            &[
                ("request_key", "TEXT"),
                ("name", "TEXT"),
                ("path", "TEXT"),
                ("digest", "TEXT"),
                ("scope", "TEXT"),
            ],
        );
        query(
            tx,
            &format!(
                "SELECT j.request_key,r.run_id,f.version_hash,r.committed_at \
            FROM {{prefix}}node_results r JOIN {inputs} ON j.path=r.requested_version \
            AND j.digest=r.digest AND j.name=r.node_name AND j.scope=r.snapshot_name \
            JOIN {{prefix}}fingerprints f ON f.execution_id=r.execution_id \
            WHERE r.location_id=$1 AND r.target=$2 AND r.store_hash=$3 AND r.status='built'"
            ),
            vec![
                P::Id(run.location_id),
                P::Text(run.target.clone()),
                P::Text(store),
                P::Json(requests.into()),
            ],
        )
        .await
    }

    async fn bind_reads(
        &self,
        tx: ControlTransaction,
        mut receipt: ResultReceipt,
        parents: &BTreeSet<String>,
    ) -> Result<(ControlTransaction, ResultReceipt), ControlError> {
        let mut requests: Vec<Value> = Vec::new();
        let snapshot = receipt.snapshot_name.as_str();
        for (request, input) in &mut receipt.inputs {
            let parent = &input.input_name;
            if !parents.contains(parent.as_str()) || input.input_kind != ASSET_KIND {
                return Err(invalid());
            }
            let path = input.input_version.as_deref().ok_or_else(invalid)?;
            let scope = if path.starts_with("snapshot=default/") {
                DEFAULT
            } else {
                snapshot
            };
            version(path, parent, scope)?;
            let evidence = &input.evidence_json;
            let fields = evidence.as_object().ok_or_else(invalid)?.len();
            match input.read_mode.as_str() {
                PAYLOAD_READ | "version" if request == parent && fields == 1 => {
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
            input.source_run_id = None;
            requests.push(json!({"request_key":request,"name":parent,"path":path,"digest":hash(&json!(input.digest))?,"scope":scope}));
        }
        let (tx, rows) = self
            .publications(tx, receipt.store_hash.clone(), requests)
            .await?;
        for row in rows {
            let request = row["request_key"].as_str().ok_or_else(invalid)?;
            let input = receipt.inputs.get_mut(request).ok_or_else(invalid)?;
            input.source_run_id =
                Some(serde_json::from_value(row["run_id"].clone()).map_err(|_| invalid())?);
        }
        Ok((tx, receipt))
    }

    async fn candidates(
        &self,
        mut tx: ControlTransaction,
        name: &str,
        body: &Value,
        item: Option<&str>,
    ) -> Result<(ControlTransaction, Value), ControlError> {
        let run = &self.request;
        let snapshot = run.snapshot.as_deref().unwrap_or("default");
        let mut candidates: Vec<Value> = Vec::new();
        for scope in [snapshot, "default"] {
            let rows;
            (tx,rows)=query(tx,"SELECT r.execution_id,r.source_version,r.digest,r.committed_at FROM {prefix}node_results r JOIN {prefix}fingerprints f USING(execution_id) WHERE r.location_id=$1 AND r.target=$2 AND r.store_hash=$3 AND r.snapshot_name=$4 AND r.cache_key=$5 AND f.version_hash=$6 AND r.status='built' AND r.node_type='asset' AND r.node_name=$7 AND r.partition_key='[]' AND r.item_key IS NOT DISTINCT FROM $8 ORDER BY r.committed_at DESC,r.execution_id DESC LIMIT 1",vec![P::Id(run.location_id),P::Text(run.target.clone()),P::Text(hash(&body["store_hash"])?),P::Text(scope.into()),P::Text(hash(&body["cache_key"])?),P::Text(hash(&body["graph"])?),P::Text(name.into()),P::OptionalText(item.map(str::to_owned))]).await?;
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
