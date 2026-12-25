//! A store's source as configured, from its location and the S3 environment it was opened with, and a live probe of it.

use std::time::{Duration, Instant};

use futures_util::StreamExt;
use object_store::aws::{AmazonS3Builder, AmazonS3ConfigKey};

use crate::run_output::constants::{FILE_SCHEME, S3_SCHEME};
use crate::run_output::models::{ArtifactStoreSource, OutputStore};

/// How long the probe waits for the store's first listing.
const PROBE_TIMEOUT: Duration = Duration::from_secs(5);
/// The longest problem text the read returns.
const PROBE_PROBLEM_BYTES: usize = 300;

/// Describes `store`, kept for `target`, and lists one entry under its prefix to tell whether it answers.
pub async fn describe_output_store(target: &str, store: &OutputStore) -> ArtifactStoreSource {
    let location: &str = store.location.as_str();
    let (kind, cloud, region, bucket, prefix): (
        &str,
        Option<String>,
        Option<String>,
        Option<String>,
        String,
    ) = if let Some(folder) = location.strip_prefix(FILE_SCHEME) {
        ("file", None, None, None, folder.to_owned())
    } else {
        let rest: &str = location.strip_prefix(S3_SCHEME).unwrap_or(location);
        let (bucket, prefix) = rest.split_once('/').unwrap_or((rest, ""));
        // The store was opened from this environment, so it names the same endpoint and region.
        let environment = AmazonS3Builder::from_env();
        let endpoint: Option<String> = environment.get_config_value(&AmazonS3ConfigKey::Endpoint);
        let cloud: String = endpoint
            .as_deref()
            .map(|url| {
                url.split("://")
                    .nth(1)
                    .unwrap_or(url)
                    .split(['/', ':'])
                    .next()
                    .unwrap_or(url)
                    .to_owned()
            })
            .unwrap_or_else(|| "aws".to_owned());
        let region: String = environment
            .get_config_value(&AmazonS3ConfigKey::Region)
            .unwrap_or_else(|| "us-east-1".to_owned());
        (
            "s3",
            Some(cloud),
            Some(region),
            Some(bucket.to_owned()),
            prefix.trim_matches('/').to_owned(),
        )
    };
    let started: Instant = Instant::now();
    let checked_at = chrono::Utc::now();
    let problem: Option<String> = match tokio::time::timeout(
        PROBE_TIMEOUT,
        store.objects.list(Some(&store.prefix)).next(),
    )
    .await
    {
        Ok(None | Some(Ok(_))) => None,
        Ok(Some(Err(error))) => Some(error.to_string()),
        Err(_) => Some(format!(
            "no answer within {} seconds",
            PROBE_TIMEOUT.as_secs()
        )),
    };
    ArtifactStoreSource {
        target: target.to_owned(),
        kind: kind.to_owned(),
        cloud,
        region,
        bucket,
        prefix,
        reachable: problem.is_none(),
        problem: problem.map(|text| {
            text.chars()
                .scan(0, |bytes, c| {
                    *bytes += c.len_utf8();
                    (*bytes <= PROBE_PROBLEM_BYTES).then_some(c)
                })
                .collect()
        }),
        checked_at,
        check_ms: i64::try_from(started.elapsed().as_millis()).unwrap_or(i64::MAX),
    }
}
