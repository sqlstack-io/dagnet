use std::time::Duration;

use reqwest::StatusCode;
use reqwest::header::{CONTENT_ENCODING, CONTENT_TYPE};

use crate::platform::constants::PUBLISH_TIMEOUT_SECONDS;
use crate::platform::models::SnapshotRecord;

use dagnet_api::api::constants::{BODY_BYTES, GZIP_ENCODING, JSON_MEDIA_TYPE};
use dagnet_api::api::errors::ClientError;
use dagnet_api::api::main::client_response::client_response;
use dagnet_store::store::main::compress::compress;

/// A host can complete an upload on its own route with the same body and timeout limits.
pub async fn send_snapshot(
    connection: &dagnet_api::api::models::ControlClient,
    path: &[&str],
    input: &impl serde::Serialize,
) -> Result<SnapshotRecord, ClientError> {
    let url = connection.endpoint(path)?;
    let body = serde_json::to_vec(input)
        .map_err(|_| ClientError::Configuration("snapshot is not serializable as JSON"))?;
    let gzipped =
        compress(&body).map_err(|_| ClientError::Configuration("snapshot could not be gzipped"))?;
    let request = |body: Vec<u8>| {
        connection
            .client
            .post(url.clone())
            .timeout(Duration::from_secs(PUBLISH_TIMEOUT_SECONDS))
            .header(CONTENT_TYPE, JSON_MEDIA_TYPE)
            .body(body)
    };
    match client_response(request(gzipped).header(CONTENT_ENCODING, GZIP_ENCODING)).await {
        Err(error)
            if error.status().is_some_and(|status| {
                status == StatusCode::BAD_REQUEST || status == StatusCode::UNSUPPORTED_MEDIA_TYPE
            }) && body.len() <= BODY_BYTES =>
        {
            client_response(request(body)).await
        }
        result => result,
    }
}
