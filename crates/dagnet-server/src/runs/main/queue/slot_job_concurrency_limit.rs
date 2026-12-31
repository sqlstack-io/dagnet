/// The job concurrency limit name of a slot key.
pub fn slot_job_concurrency_limit(key: &str) -> &str {
    key.rsplit_once('/')
        .map_or(key, |(_, job_concurrency_limit)| job_concurrency_limit)
}
