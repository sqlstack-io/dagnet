//! An asset target's node list is its current snapshot's assets and checks, and each node's state is its latest success or failure there.

use std::collections::BTreeMap;
use std::sync::Arc;

use uuid::Uuid;

use crate::node_states::models::{CheckDelta, NoExtra, SnapshotCatalog, TargetView};
use crate::node_states::types::{CheckHost, NodeStateHost, TargetRead};
use crate::scheduler::_helpers::asset::manual::{asset_node_rows, decode_asset_nodes};
use crate::scheduler::models::{AssetNode, AssetNodeState, AssetRunHost, DecidedNode};
use crate::snapshots::main::read_current_record::read_current_record;
use dagnet_store::store::errors::ControlError;
use dagnet_store::store::main::begin::begin;
use dagnet_store::store::main::commit::commit;
use dagnet_store::store::main::decode_row::decode_row;
use dagnet_store::store::main::query::query;
use dagnet_store::store::models::{ControlStore, ControlTransaction, Parameter, TransactionMode};

/// The target's checks' successes and failures, in the order they were recorded.
const DECIDED_CHECKS: &str = "SELECT n.node_key, n.status, n.run_id, n.ended_at, n.finished_storage_id AS storage_id \
    FROM {prefix}run_nodes n JOIN {prefix}runs r ON r.run_id=n.run_id \
    LEFT JOIN {prefix}publications p ON p.snapshot_id=r.snapshot_id \
    WHERE r.location_id=$1 AND r.target=$2 AND COALESCE(p.name,'default')='default' AND n.kind='check' AND n.finished_storage_id IS NOT NULL \
    AND n.status IN ('success', 'failed') ORDER BY n.finished_storage_id";

/// How many of a check's latest outcomes the list of every check's newest result carries.
const RECENT_CHECK_OUTCOMES: usize = 20;

/// One check's successes and failures on the target, newest first.
const CHECK_HISTORY: &str = "SELECT n.node_key, n.status, n.run_id, n.ended_at, n.finished_storage_id AS storage_id \
    FROM {prefix}run_nodes n JOIN {prefix}runs r ON r.run_id=n.run_id \
    LEFT JOIN {prefix}publications p ON p.snapshot_id=r.snapshot_id \
    WHERE r.location_id=$1 AND r.target=$2 AND COALESCE(p.name,'default')='default' AND n.node_key=$3 AND n.finished_storage_id IS NOT NULL \
    AND n.status IN ('success', 'failed') ORDER BY n.finished_storage_id DESC LIMIT $4";

/// The target's successes and failures recorded after `$3`, in the order they were recorded, each with the definition its run built.
pub(crate) const DECIDED_NODES: &str = "SELECT n.node_key, n.status, n.run_id, n.ended_at, n.finished_storage_id AS storage_id, \
    s.node_hash AS definition_hash \
    FROM {prefix}run_nodes n JOIN {prefix}runs r ON r.run_id=n.run_id \
    LEFT JOIN {prefix}snapshot_nodes s ON s.snapshot_id=r.snapshot_id AND s.node_key=n.node_key \
    LEFT JOIN {prefix}publications p ON p.snapshot_id=r.snapshot_id \
    WHERE r.location_id=$1 AND r.target=$2 AND n.finished_storage_id>$3 \
    AND COALESCE(p.name,'default')=$4 \
    AND n.status IN ('success', 'failed') ORDER BY n.finished_storage_id";

/// Apply each outcome in storage order, including intermediate results within one refresh.
fn record_check(mut state: AssetNodeState, previous: Option<AssetNodeState>) -> AssetNodeState {
    if let Some(previous) = previous {
        state.recent_outcomes = previous.recent_outcomes;
    }
    state.recent_outcomes.push(state.status.clone());
    if state.recent_outcomes.len() > RECENT_CHECK_OUTCOMES {
        state.recent_outcomes.remove(0);
    }
    state
}

impl NodeStateHost for AssetRunHost {
    type Record = AssetNode;
    type State = AssetNodeState;
    type Extra = NoExtra;
    type Inputs = ();

    /// While the snapshot is unchanged, only outcomes recorded after the newest one held are read. A new snapshot's bodies are decoded after the commit, so decoding a large project never holds a transaction open.
    async fn read_target(
        store: &ControlStore,
        (location_id, target): (Uuid, &str),
        previous: Option<Arc<TargetView<Self>>>,
    ) -> Result<TargetRead<Self>, ControlError> {
        let transaction = begin(store, TransactionMode::Read).await?;
        let (transaction, snapshot) =
            read_current_record(transaction, (location_id, target)).await?;
        let snapshot_id = snapshot.map(|snapshot| snapshot.snapshot_id);
        let held = previous.filter(|view| view.catalog.snapshot_id == snapshot_id);
        let (transaction, unread) = match (&held, snapshot_id) {
            (None, Some(snapshot_id)) => asset_node_rows(transaction, snapshot_id).await?,
            _ => (transaction, Vec::new()),
        };
        let mut states: BTreeMap<String, AssetNodeState> = held
            .as_ref()
            .map(|view| (*view.states).clone())
            .unwrap_or_default();
        let after = states
            .values()
            .map(|state| state.storage_id)
            .max()
            .unwrap_or(0);
        let (transaction, rows) = query(
            transaction,
            DECIDED_NODES,
            vec![
                Parameter::Id(location_id),
                Parameter::Text(target.to_owned()),
                Parameter::Integer(after),
                Parameter::Text(dagnet_store::snapshots::constants::DEFAULT.into()),
            ],
        )
        .await?;
        commit(transaction).await?;
        let catalog = match held {
            Some(view) => view.catalog.clone(),
            None => Arc::new(SnapshotCatalog::new(
                snapshot_id,
                decode_asset_nodes(unread)?,
                (),
            )),
        };
        let listed: std::collections::HashMap<&str, bool> = catalog
            .records
            .iter()
            .map(|node| (node.key.as_str(), node.check))
            .collect();
        for row in rows {
            let mut decided: DecidedNode = decode_row(row)?;
            if let Some(&check) = listed.get(decided.node_key.as_str()) {
                if check {
                    decided.state = record_check(decided.state, states.remove(&decided.node_key));
                }
                states.insert(decided.node_key, decided.state);
            }
        }
        Ok((catalog, states, NoExtra {}))
    }

    async fn changed_checks(
        _: &ControlStore,
        _: (Uuid, &str),
        _: Option<&serde_json::Value>,
        changed: Option<&BTreeMap<String, AssetNodeState>>,
    ) -> Result<CheckDelta, ControlError> {
        let Some(states) = changed else {
            return Ok(CheckDelta::default());
        };
        let mut rows: Vec<serde_json::Value> = Vec::new();
        for (key, state) in states {
            if !state.recent_outcomes.is_empty() {
                rows.push(
                    serde_json::to_value(DecidedNode {
                        node_key: key.clone(),
                        state: AssetNodeState {
                            definition_hash: None,
                            ..state.clone()
                        },
                    })
                    .map_err(|error| ControlError::Invalid(error.to_string()))?,
                );
            }
        }
        Ok(CheckDelta {
            cursor: None,
            rows: Some(rows),
        })
    }
}

/// An asset check's results are its run nodes; asset checks keep no rows as evidence.
impl CheckHost for AssetRunHost {
    type CheckResult = DecidedNode;
    type Evidence = serde_json::Value;

    async fn latest_checks(
        transaction: ControlTransaction,
        (location_id, target): (Uuid, &str),
    ) -> Result<(ControlTransaction, Vec<DecidedNode>), ControlError> {
        let (transaction, rows) = query(
            transaction,
            DECIDED_CHECKS,
            vec![
                Parameter::Id(location_id),
                Parameter::Text(target.to_owned()),
            ],
        )
        .await?;
        let mut latest: BTreeMap<String, DecidedNode> = BTreeMap::new();
        for row in rows {
            let mut decided: DecidedNode = decode_row(row)?;
            let previous = latest.remove(&decided.node_key).map(|node| node.state);
            decided.state = record_check(decided.state, previous);
            latest.insert(decided.node_key.clone(), decided);
        }
        Ok((transaction, latest.into_values().collect()))
    }

    async fn check_history(
        transaction: ControlTransaction,
        (location_id, target, check_key): (Uuid, &str, &str),
        limit: u32,
    ) -> Result<(ControlTransaction, Vec<DecidedNode>), ControlError> {
        let (transaction, rows) = query(
            transaction,
            CHECK_HISTORY,
            vec![
                Parameter::Id(location_id),
                Parameter::Text(target.to_owned()),
                Parameter::Text(check_key.to_owned()),
                Parameter::Integer(i64::from(limit)),
            ],
        )
        .await?;
        let results = rows
            .into_iter()
            .map(decode_row)
            .collect::<Result<Vec<DecidedNode>, ControlError>>()?;
        Ok((transaction, results))
    }

    async fn check_evidence(
        _: &ControlStore,
        _: (&dagnet_auth::credentials::models::AuditContext, Uuid),
        _: (Uuid, &str, &str),
        _: Uuid,
    ) -> Result<Option<serde_json::Value>, ControlError> {
        Ok(None)
    }

    async fn run_check_evidence(
        _: &ControlStore,
        _: (&dagnet_auth::credentials::models::AuditContext, Uuid),
        _: ((Uuid, &str, Uuid), &str),
        _: crate::api::models::DefaultRole,
    ) -> Result<Option<serde_json::Value>, ControlError> {
        Ok(None)
    }
}
