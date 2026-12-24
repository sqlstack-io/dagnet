//! The jobs and groups this server's pool caps lower, as one health observation of the current snapshot.

use crate::declarations::models::JobRecord;
use crate::location_health::models::PoolCapWarning;
use crate::runs::models::RunKind;

/// Each clamped pool of `jobs`, in job then pool order.
pub fn pool_cap_warnings<W>(jobs: &[JobRecord<W>]) -> Vec<PoolCapWarning> {
    let mut warnings: Vec<PoolCapWarning> = Vec::new();
    for job in jobs {
        for pool in &job.pools {
            let Some(cap) = pool.cap else {
                continue;
            };
            if !pool.clamped {
                continue;
            }
            let noun = match job.kind {
                RunKind::JobGroup => "job group",
                RunKind::Job | RunKind::Adhoc => "job",
            };
            warnings.push(PoolCapWarning {
                job_key: job.job_key.clone(),
                kind: job.kind,
                pool: pool.pool.clone(),
                amount: pool.amount,
                cap,
                message: format!(
                    "{} {} takes {} of pool {}; this server caps it at {cap}, so it runs alone \
                     in that pool",
                    noun, job.job_key, pool.amount, pool.pool
                ),
            });
        }
    }
    warnings
}
