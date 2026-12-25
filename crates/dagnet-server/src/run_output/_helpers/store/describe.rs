//! What an artifact store's configuration says about where it is, and whether it answers now.

use futures_util::StreamExt;
use object_store::aws::{AmazonS3Builder, AmazonS3ConfigKey};

use crate::run_output::constants::{
    DEFAULT_S3_CLOUD, DEFAULT_S3_REGION, FILE_SCHEME, PROBE_PROBLEM_BYTES, PROBE_TIMEOUT, S3_SCHEME,
};
use crate::run_output::models::{OutputStore, StoreLocation};

/// The kind, cloud, region, bucket and prefix of the store at `location`; an S3 store's cloud and region come from the environment it was opened with.
pub(crate) fn store_location(location: &str) -> StoreLocation {
    let Some(rest) = location.strip_prefix(S3_SCHEME) else {
        return StoreLocation {
            kind: "file",
            cloud: None,
            region: None,
            bucket: None,
            prefix: location
                .strip_prefix(FILE_SCHEME)
                .unwrap_or(location)
                .to_owned(),
        };
    };
    let (bucket, prefix) = rest.split_once('/').unwrap_or((rest, ""));
    let environment: AmazonS3Builder = AmazonS3Builder::from_env();
    let cloud: String = environment
        .get_config_value(&AmazonS3ConfigKey::Endpoint)
        .as_deref()
        .map_or_else(|| DEFAULT_S3_CLOUD.to_owned(), endpoint_host);
    let region: String = environment
        .get_config_value(&AmazonS3ConfigKey::Region)
        .unwrap_or_else(|| DEFAULT_S3_REGION.to_owned());
    StoreLocation {
        kind: "s3",
        cloud: Some(cloud),
        region: Some(region),
        bucket: Some(bucket.to_owned()),
        prefix: prefix.trim_matches('/').to_owned(),
    }
}

/// The host of an S3-compatible endpoint URL, without its scheme, port or path.
fn endpoint_host(url: &str) -> String {
    let rest: &str = url.split_once("://").map_or(url, |(_, rest)| rest);
    rest.split(['/', ':']).next().unwrap_or(rest).to_owned()
}

/// Why listing one entry under the store's prefix failed or took too long; `None` when it answered.
pub(crate) async fn probe_problem(store: &OutputStore) -> Option<String> {
    let listed = tokio::time::timeout(
        PROBE_TIMEOUT,
        store.objects.list(Some(&store.prefix)).next(),
    )
    .await;
    let text: String = match listed {
        Ok(None | Some(Ok(_))) => return None,
        Ok(Some(Err(error))) => error.to_string(),
        Err(_) => format!("no answer within {} seconds", PROBE_TIMEOUT.as_secs()),
    };
    Some(truncated(&text))
}

/// `text` cut to at most `PROBE_PROBLEM_BYTES` bytes, on a character boundary.
fn truncated(text: &str) -> String {
    let mut end: usize = text.len().min(PROBE_PROBLEM_BYTES);
    while !text.is_char_boundary(end) {
        end -= 1;
    }
    text[..end].to_owned()
}
