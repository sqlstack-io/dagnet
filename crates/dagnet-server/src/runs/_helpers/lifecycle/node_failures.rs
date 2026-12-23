//! Failed nodes' errors as people read them: the code its row holds, and the message, phase and warnings its finish event recorded.

use std::collections::{BTreeMap, BTreeSet};

use serde_json::{Value, json};
use uuid::Uuid;

use crate::runs::models::{RunNodeErrorKey, RunNodeErrorRead, RunNodeFailure};
use crate::runs::types::{RunChangeKind, RunReadHost};
use dagnet_auth::credentials::main::audit::append_audit::append_audit;
use dagnet_auth::credentials::models::AuditContext;
use dagnet_store::store::errors::ControlError;
use dagnet_store::store::main::query::query;
use dagnet_store::store::models::{ControlTransaction, Parameter};
use dagnet_store::store::types::Row;

/// A node's granting role, or its audited and shown refusal.
pub(crate) type NodeErrorGrant = Result<String, (String, String)>;
/// Each found failure by run and node.
pub(crate) type NodeFailures = BTreeMap<(Uuid, String), RunNodeFailure>;

/// The failures of the granted nodes among `keys`, with each node's project path from its run's snapshot.
pub(crate) async fn read_node_failures<H: RunReadHost>(
    transaction: ControlTransaction,
    place: (Uuid, &str),
    (keys, grants): (&[RunNodeErrorKey], &[NodeErrorGrant]),
) -> Result<(ControlTransaction, NodeFailures), ControlError> {
    let granted: Vec<&RunNodeErrorKey> = keys
        .iter()
        .zip(grants)
        .filter_map(|(key, grant)| match grant {
            Ok(_) => Some(key),
            Err(_) => None,
        })
        .collect();
    if granted.is_empty() {
        return Ok((transaction, NodeFailures::new()));
    }
    let (transaction, found) = failure_rows::<H>(transaction, place, &granted).await?;
    let mut by_snapshot: BTreeMap<Uuid, BTreeSet<String>> = BTreeMap::new();
    for (_, snapshot_id, failure) in &found {
        by_snapshot
            .entry(*snapshot_id)
            .or_default()
            .insert(failure.node_key.clone());
    }
    let (transaction, paths) = H::node_paths(transaction, by_snapshot).await?;
    let failures: NodeFailures = found
        .into_iter()
        .map(|(run_id, snapshot_id, mut failure)| {
            failure.path = paths.get(&(snapshot_id, failure.node_key.clone())).cloned();
            ((run_id, failure.node_key.clone()), failure)
        })
        .collect();
    Ok((transaction, failures))
}

/// Each key's answer in the order asked, audited as `error.read` where granted and `authorization.denied` where not.
pub(crate) async fn audit_node_error_reads<S: serde::Serialize>(
    mut transaction: ControlTransaction,
    mut context: AuditContext,
    (keys, scopes): (&[RunNodeErrorKey], &[S]),
    (grants, found): (Vec<NodeErrorGrant>, &NodeFailures),
) -> Result<(ControlTransaction, Vec<RunNodeErrorRead>), ControlError> {
    let mut reads: Vec<RunNodeErrorRead> = Vec::with_capacity(keys.len());
    for ((key, scope), grant) in keys.iter().zip(scopes).zip(grants) {
        let mut read = RunNodeErrorRead {
            run_id: key.run_id,
            node_key: key.node_key.clone(),
            error: None,
            refusal: None,
            decision_id: None,
        };
        let (event_id, kind, detail): (Uuid, &str, Value) = match grant {
            Ok(role) => {
                read.error = found.get(&(key.run_id, key.node_key.clone())).cloned();
                context.granting_role = role;
                let detail = json!({"run_id": key.run_id, "found": read.error.is_some()});
                (Uuid::now_v7(), "error.read", detail)
            }
            Err((audited, shown)) => {
                let decision_id = Uuid::now_v7();
                context.granting_role = "none".into();
                read.refusal = Some(shown);
                read.decision_id = Some(decision_id);
                let detail =
                    json!({"decision_id": decision_id, "allowed": false, "reason": audited});
                (decision_id, "authorization.denied", detail)
            }
        };
        transaction = append_audit(
            transaction,
            &context,
            (event_id, kind),
            (json!(scope), json!(null), detail),
        )
        .await?;
        reads.push(read);
    }
    Ok((transaction, reads))
}

/// A found failure: its run, that run's snapshot, and the failure without its path.
type FoundFailure = (Uuid, Uuid, RunNodeFailure);

/// The keys' failures in one statement, each with its run and that run's snapshot.
async fn failure_rows<H: RunReadHost>(
    transaction: ControlTransaction,
    (location_id, target): (Uuid, &str),
    keys: &[&RunNodeErrorKey],
) -> Result<(ControlTransaction, Vec<FoundFailure>), ControlError> {
    let mut parameters: Vec<Parameter> =
        vec![Parameter::Id(location_id), Parameter::Text(target.into())];
    let mut pairs: Vec<String> = Vec::with_capacity(keys.len());
    for key in keys {
        let at = parameters.len();
        pairs.push(format!("(${},${})", at + 1, at + 2));
        parameters.push(Parameter::Id(key.run_id));
        parameters.push(Parameter::Text(key.node_key.clone()));
    }
    let (transaction, rows) = query(
        transaction,
        &format!(
            "SELECT r.run_id, r.snapshot_id, n.node_key, n.error_code, e.payload FROM {{prefix}}runs r \
             JOIN {{prefix}}run_nodes n ON n.run_id=r.run_id AND n.kind IN ({}) \
             LEFT JOIN {{events}} e ON e.storage_id=n.finished_storage_id \
             WHERE r.location_id=$1 AND r.target=$2 AND (r.run_id, n.node_key) IN ({})",
            H::LISTED_NODE_KINDS,
            pairs.join(",")
        ),
        parameters,
    )
    .await?;
    let found: Vec<FoundFailure> = rows
        .iter()
        .map(found_failure::<H>)
        .collect::<Result<_, _>>()?;
    Ok((transaction, found))
}

/// One failure row: its run, snapshot, code and the message, phase and warnings its finish event recorded.
fn found_failure<H: RunReadHost>(row: &Row) -> Result<FoundFailure, ControlError> {
    let invalid = |error: serde_json::Error| ControlError::Invalid(error.to_string());
    let ((message, phase), warnings) = H::Change::stored(&row["payload"])?
        .map_or_else(Default::default, RunChangeKind::node_report);
    Ok((
        serde_json::from_value(row["run_id"].clone()).map_err(invalid)?,
        serde_json::from_value(row["snapshot_id"].clone()).map_err(invalid)?,
        RunNodeFailure {
            node_key: row["node_key"].as_str().unwrap_or_default().to_owned(),
            error_code: row["error_code"].as_str().map(str::to_owned),
            message,
            path: None,
            phase,
            warnings,
            url: None,
            logs_url: None,
        },
    ))
}
