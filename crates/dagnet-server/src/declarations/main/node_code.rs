//! Read only the lines of an authorized node in the selected publication.
use crate::declarations::constants::{SOURCE_DOCUMENT_PREFIX, SOURCE_LINES_DOCUMENT};
use crate::declarations::models::{NodeCode, SourceLines};
use crate::snapshots::main::read_snapshot_documents::read_snapshot_documents;
use dagnet_store::store::errors::ControlError;
use dagnet_store::store::models::ControlTransaction;
use serde::Deserialize;
use uuid::Uuid;
pub(crate) async fn node_code(
    transaction: ControlTransaction,
    snapshot_id: Uuid,
    node_key: &str,
) -> Result<(ControlTransaction, Option<NodeCode>), ControlError> {
    let (transaction, documents) =
        read_snapshot_documents(transaction, snapshot_id, Some(&[SOURCE_LINES_DOCUMENT])).await?;
    let Some(lines) = documents
        .get(SOURCE_LINES_DOCUMENT)
        .and_then(|document| document[SOURCE_LINES_DOCUMENT].get(node_key))
    else {
        return Ok((transaction, None));
    };
    let lines = SourceLines::deserialize(lines)
        .map_err(|error| ControlError::Invalid(format!("source_lines document: {error}")))?;
    let kind = format!("{SOURCE_DOCUMENT_PREFIX}{}", lines.path);
    let (transaction, documents) =
        read_snapshot_documents(transaction, snapshot_id, Some(&[kind.as_str()])).await?;
    let Some(text) = documents
        .get(&kind)
        .and_then(|document| document["text"].as_str())
    else {
        return Ok((transaction, None));
    };
    let first = lines.line as usize - 1;
    let source = text
        .lines()
        .skip(first)
        .take(lines.end_line as usize - first)
        .collect::<Vec<_>>()
        .join("\n");
    Ok((
        transaction,
        Some(NodeCode {
            path: lines.path,
            line: lines.line,
            end_line: lines.end_line,
            source,
        }),
    ))
}
