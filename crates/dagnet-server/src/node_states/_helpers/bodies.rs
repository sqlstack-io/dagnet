//! Response bodies are serialized once, off the async workers: the node list once per snapshot, which also tags it, the states once per view, and the check list once per change, tagged by its content.

use std::sync::Arc;

use axum::body::Bytes;
use dagnet_core::digest::main::sha256_hex::sha256_hex;
use uuid::Uuid;

use crate::api::models::CachedJson;
use crate::node_states::constants::CHECKS_TAG_DIGEST_CHARS;
use crate::node_states::models::{HeldCheckList, NodeStatesRecord, TargetView};
use crate::node_states::types::{CheckHost, NodeStateHost};
use dagnet_store::store::errors::ControlError;

/// The snapshot's node list without states; an empty list before the first publication.
pub(crate) async fn nodes_json<H: NodeStateHost>(
    view: &Arc<TargetView<H>>,
) -> Result<CachedJson, ControlError> {
    let catalog = view.catalog.clone();
    let body = view
        .catalog
        .body
        .get_or_try_init(|| {
            serialized(move || {
                #[cfg(any(test, feature = "test-support"))]
                crate::node_states::testing::count_body(crate::node_states::testing::NODE_LIST);
                serde_json::to_vec(&catalog.records)
            })
        })
        .await?
        .clone();
    Ok(CachedJson {
        etag: view
            .catalog
            .snapshot_id
            .map(|snapshot_id| format!("\"{snapshot_id}\"")),
        body,
    })
}

/// The view's states with its snapshot, version and the host's extra.
pub(crate) async fn states_json<H: NodeStateHost>(
    view: &Arc<TargetView<H>>,
) -> Result<CachedJson, ControlError> {
    let held = view.clone();
    let body = view
        .states_body
        .get_or_try_init(|| {
            serialized(move || {
                #[cfg(any(test, feature = "test-support"))]
                crate::node_states::testing::count_body(crate::node_states::testing::STATES);
                serde_json::to_vec(&NodeStatesRecord {
                    snapshot_id: held.catalog.snapshot_id,
                    version: held.version,
                    states: (*held.states).clone(),
                    extra: (*held.extra).clone(),
                })
            })
        })
        .await?
        .clone();
    Ok(CachedJson { etag: None, body })
}

/// The check list, tagged by its snapshot and a digest of the body, so the same results give the same tag on any server.
pub(crate) async fn checks_json<H: CheckHost>(
    snapshot_id: Option<Uuid>,
    checks: Vec<H::CheckResult>,
) -> Result<HeldCheckList, ControlError> {
    let (body, digest, failing_checks) = tokio::task::spawn_blocking(move || {
        let body = serde_json::to_vec(&checks)
            .map_err(|error| ControlError::Invalid(error.to_string()))?;
        let digest = sha256_hex(&body);
        Ok::<_, ControlError>((Bytes::from(body), digest, H::failing_check_count(&checks)))
    })
    .await??;
    let digest = &digest[..CHECKS_TAG_DIGEST_CHARS];
    let etag = Some(match snapshot_id {
        Some(snapshot_id) => format!("\"{snapshot_id}:{digest}\""),
        None => format!("\"{digest}\""),
    });
    Ok(HeldCheckList {
        snapshot_id,
        json: CachedJson { etag, body },
        failing_checks,
    })
}

async fn serialized(
    write: impl FnOnce() -> serde_json::Result<Vec<u8>> + Send + 'static,
) -> Result<Bytes, ControlError> {
    tokio::task::spawn_blocking(move || {
        write()
            .map(Bytes::from)
            .map_err(|error| ControlError::Invalid(error.to_string()))
    })
    .await?
}
