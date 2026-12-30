//! The jobs and groups this server's job concurrency caps lower, as one health observation of the current snapshot.

use crate::declarations::models::JobRecord;
use crate::location_health::models::JobConcurrencyCapWarning;
use crate::runs::models::RunKind;

/// Each clamped job concurrency limit of `jobs`, in job then job concurrency limit order.
pub fn job_concurrency_cap_warnings<W>(jobs: &[JobRecord<W>]) -> Vec<JobConcurrencyCapWarning> {
    let mut warnings: Vec<JobConcurrencyCapWarning> = Vec::new();
    for job in jobs {
        for job_concurrency_limit in &job.job_concurrency_limits {
            let Some(cap) = job_concurrency_limit.cap else {
                continue;
            };
            if !job_concurrency_limit.clamped {
                continue;
            }
            let noun = match job.kind {
                RunKind::JobGroup => "job group",
                RunKind::Job | RunKind::Adhoc => "job",
            };
            warnings.push(JobConcurrencyCapWarning {
                job_key: job.job_key.clone(),
                kind: job.kind,
                job_concurrency_limit: job_concurrency_limit.job_concurrency_limit.clone(),
                amount: job_concurrency_limit.amount,
                cap,
                message: format!(
                    "{} {} takes {} under job concurrency limit {}; this server caps it at {cap}, so it runs alone \
                     under that limit",
                    noun, job.job_key, job_concurrency_limit.amount, job_concurrency_limit.job_concurrency_limit
                ),
            });
        }
    }
    warnings
}
