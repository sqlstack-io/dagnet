//! Snapshot publication rows: each table's rows go in a few statements of bounded size, however many nodes there are.

use std::collections::BTreeMap;

use serde_json::{Value, json};
use uuid::Uuid;

use crate::snapshots::models::{Generation, Source};
use crate::store::errors::ControlError;
use crate::store::main::query::query;
use crate::store::models::{ControlTransaction, Parameter};
use dagnet_core::snapshot::models::{PreparedNode, PreparedSnapshot};

pub(crate) fn checkout_source(mut row: crate::store::types::Row) -> Result<Source, ControlError> {
    serde_json::from_value(row.remove("source").unwrap_or_default())
        .map_err(|e| ControlError::Invalid(e.to_string()))
}

/// Node and source membership depends only on the input, so encode it before taking the writer.
#[derive(Debug)]
pub(crate) struct Membership {
    nodes: Vec<String>,
    sources: Vec<String>,
}

pub(crate) fn membership(nodes: &BTreeMap<String, PreparedNode>) -> Membership {
    let mut node_rows: Vec<Value> = Vec::with_capacity(nodes.len());
    let mut source_rows: Vec<Value> = Vec::new();
    let mut owners: BTreeMap<Vec<(&str, &str)>, &str> = BTreeMap::new();
    for (key, node) in nodes {
        let sources: Vec<_> = node
            .sources
            .iter()
            .map(|(kind, (hash, _))| (*kind, hash.as_str()))
            .collect();
        let owner = owners.entry(sources).or_insert(key);
        if *owner == key {
            for (kind, (hash, _)) in &node.sources {
                source_rows.push(json!({"node_key": key, "kind": kind, "text_hash": hash}));
            }
        }
        node_rows.push(
            json!({"node_key": key, "node_kind": node.kind, "node_hash": node.hash,
            "source_owner": (*owner != key && !node.sources.is_empty()).then_some(*owner)}),
        );
    }
    Membership {
        nodes: encode_rows(node_rows),
        sources: encode_rows(source_rows),
    }
}

fn encode_rows(rows: Vec<Value>) -> Vec<String> {
    ControlTransaction::json_chunks(rows)
        .into_iter()
        .map(|chunk| Value::Array(chunk).to_string())
        .collect()
}

/// Changes still depend on the generation current under the writer lock.
pub(crate) async fn store_contents(
    transaction: ControlTransaction,
    record: Generation<'_>,
    prepared: &PreparedSnapshot,
    membership: Membership,
) -> Result<ControlTransaction, ControlError> {
    let snapshot_id = record.snapshot_id;
    let transaction = insert_rows(
        transaction,
        snapshot_id,
        (
            "{prefix}snapshot_nodes",
            &[
                ("node_key", "TEXT"),
                ("node_kind", "TEXT"),
                ("node_hash", "TEXT"),
                ("source_owner", "TEXT"),
            ],
        ),
        membership.nodes,
    )
    .await?;
    let transaction = insert_rows(
        transaction,
        snapshot_id,
        (
            "{prefix}source_links",
            &[
                ("node_key", "TEXT"),
                ("kind", "TEXT"),
                ("text_hash", "TEXT"),
            ],
        ),
        membership.sources,
    )
    .await?;
    let transaction = store_documents(transaction, snapshot_id, &prepared.documents).await?;
    store_changes(transaction, record).await
}

/// Store which document of each kind `snapshot_id` has.
async fn store_documents(
    transaction: ControlTransaction,
    snapshot_id: Uuid,
    documents: &BTreeMap<String, (String, Vec<u8>)>,
) -> Result<ControlTransaction, ControlError> {
    let rows: Vec<Value> = documents
        .iter()
        .map(|(kind, (hash, _))| json!({"kind": kind, "document_hash": hash}))
        .collect();
    insert_rows(
        transaction,
        snapshot_id,
        (
            "{prefix}snapshot_documents",
            &[("kind", "TEXT"), ("document_hash", "TEXT")],
        ),
        encode_rows(rows),
    )
    .await
}

/// Compare both generations in the store before moving the current pointer, numbering only changed keys in byte order.
async fn store_changes(
    transaction: ControlTransaction,
    record: Generation<'_>,
) -> Result<ControlTransaction, ControlError> {
    let key = transaction.byte_order("node_key");
    let mut args = vec![
        Parameter::Id(record.snapshot_id),
        Parameter::Id(record.location_id),
        Parameter::Text(record.target.to_owned()),
    ];
    let previous = if let Some(name) = record.name {
        args.push(Parameter::Text(name.to_owned()));
        "SELECT snapshot_id FROM {prefix}publications WHERE location_id=$2 AND target=$3 AND name=$4 AND generation IS NOT NULL ORDER BY generation DESC LIMIT 1"
    } else {
        "SELECT snapshot_id FROM {prefix}current_snapshots WHERE location_id=$2 AND target=$3"
    };
    let (transaction, _) = query(
        transaction,
        &format!("WITH generations AS (\
            SELECT node_key, NULL AS old_hash, node_hash AS new_hash FROM {{prefix}}snapshot_nodes WHERE snapshot_id=$1 \
            UNION ALL SELECT n.node_key, n.node_hash, NULL FROM {{prefix}}snapshot_nodes n \
            WHERE n.snapshot_id=({previous})\
         ), hashes AS (SELECT {key} AS node_key, MAX(old_hash) AS before_hash, MAX(new_hash) AS after_hash \
            FROM generations GROUP BY {key}) \
         INSERT INTO {{prefix}}snapshot_changes (snapshot_id, change_seq, change_kind, subject_key, before_hash, after_hash) \
         SELECT $1, ROW_NUMBER() OVER (ORDER BY {key}) - 1, \
            CASE WHEN before_hash IS NULL THEN 'added' WHEN after_hash IS NULL THEN 'removed' ELSE 'changed' END, \
            node_key, before_hash, after_hash FROM hashes WHERE before_hash IS DISTINCT FROM after_hash"),
        args,
    )
    .await?;
    Ok(transaction)
}

/// Insert `rows`, objects of `columns` with their PostgreSQL types, into `table` for `snapshot_id`.
async fn insert_rows(
    transaction: ControlTransaction,
    snapshot_id: Uuid,
    (table, columns): (&str, &[(&str, &str)]),
    rows: Vec<String>,
) -> Result<ControlTransaction, ControlError> {
    if rows.is_empty() {
        return Ok(transaction);
    }
    let source = transaction.json_rows("$2", columns);
    let names: Vec<&str> = columns.iter().map(|(column, _)| *column).collect();
    let selected: Vec<String> = names.iter().map(|column| format!("j.{column}")).collect();
    let statement = format!(
        "INSERT INTO {table} (snapshot_id, {}) SELECT $1, {} FROM {source}",
        names.join(", "),
        selected.join(", ")
    );
    let mut transaction = transaction;
    for chunk in rows {
        (transaction, _) = query(
            transaction,
            &statement,
            vec![Parameter::Id(snapshot_id), Parameter::Text(chunk)],
        )
        .await?;
    }
    Ok(transaction)
}
