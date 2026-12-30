//! A declaration consumes a positive whole number of slots.
use crate::rules::constants::MAX_JOB_CONCURRENCY_LIMIT;
use crate::rules::models::Problem;

pub fn job_concurrency_limit_amount(
    job_concurrency_limit: &str,
    value: i64,
) -> Result<u32, Problem> {
    let invalid = || {
        Problem::plain(format!(
            "job_concurrency_limits.{job_concurrency_limit} must take a whole number of slots from 1 to {MAX_JOB_CONCURRENCY_LIMIT}, such as {job_concurrency_limit} = 1"
        )).at(format!("job_concurrency_limits.{job_concurrency_limit}"))
    };
    if !(1..=MAX_JOB_CONCURRENCY_LIMIT).contains(&value) {
        return Err(invalid());
    }
    u32::try_from(value).map_err(|_| invalid())
}
