//! A person reads one node's source from the current snapshot, when they may view that node.

use serde::Deserialize;
use uuid::Uuid;

use crate::access::main::listing_read::listing_read;
use crate::api::models::DefaultRole;
use crate::declarations::constants::{SOURCE_DOCUMENT_PREFIX, SOURCE_LINES_DOCUMENT};
use crate::declarations::models::{NodeCode, SourceLines};
use crate::snapshots::main::read_current_record::read_current_record;
use crate::snapshots::main::read_snapshot_documents::read_snapshot_documents;
use dagnet_auth::access::types::{AccessAction, AmbientGrant};
use dagnet_auth::credentials::models::AuditContext;
use dagnet_store::store::errors::ControlError;
use dagnet_store::store::models::ControlStore;

/// The node's own lines from its file, or none without a current snapshot, a view of the node or a published source.
pub async fn read_person_node_code<A: AccessAction + Send + Sync>(
    store: &ControlStore,
    credentials: (&AuditContext, Uuid),
    (location_id, target, node_key): (Uuid, &str, &str),
    default_role: DefaultRole,
) -> Result<Option<NodeCode>, ControlError>
where
    DefaultRole: AmbientGrant<A>,
{
    listing_read::<A, _, _>(
        store,
        (credentials, default_role),
        (location_id, target),
        |transaction, visible| async move {
            if !visible.contains(node_key) {
                return Ok((transaction, None));
            }
            let (transaction, snapshot) =
                read_current_record(transaction, (location_id, target)).await?;
            let Some(snapshot) = snapshot else {
                return Ok((transaction, None));
            };
            let (transaction, documents) = read_snapshot_documents(
                transaction,
                snapshot.snapshot_id,
                Some(&[SOURCE_LINES_DOCUMENT]),
            )
            .await?;
            let Some(lines) = documents
                .get(SOURCE_LINES_DOCUMENT)
                .and_then(|document| document[SOURCE_LINES_DOCUMENT].get(node_key))
            else {
                return Ok((transaction, None));
            };
            let lines = SourceLines::deserialize(lines).map_err(|error| {
                ControlError::Invalid(format!("source_lines document: {error}"))
            })?;
            let kind = format!("{SOURCE_DOCUMENT_PREFIX}{}", lines.path);
            let (transaction, documents) =
                read_snapshot_documents(transaction, snapshot.snapshot_id, Some(&[kind.as_str()]))
                    .await?;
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
        },
    )
    .await
}
