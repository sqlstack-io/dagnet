//! A location worker sends retained compiled data over HTTP and never opens the control store.

use crate::platform::models::SnapshotRecord;
use dagnet_api::api::models::ClientRelease;

use dagnet_api::api::errors::ClientError;
use dagnet_api::api::main::connect_client::connect_client;

/// Sends the snapshot gzip-encoded, and once more as plain JSON when a server refuses the encoding and the plain body fits the wire bound.
pub async fn publish_remote_snapshot(
    (server_url, bearer, release): (&str, &str, ClientRelease),
    (location_id, target): (uuid::Uuid, &str),
    input: &impl serde::Serialize,
) -> Result<SnapshotRecord, ClientError> {
    let connection = connect_client(server_url, bearer, release)?;
    super::send_snapshot::send_snapshot(
        &connection,
        &[
            "api",
            "locations",
            &location_id.to_string(),
            "targets",
            target,
            "snapshots",
        ],
        input,
    )
    .await
}
