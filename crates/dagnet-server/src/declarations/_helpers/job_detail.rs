//! Display projections of a declaration: pools against this server's caps and the settings a reader sees.

use std::collections::{BTreeMap, BTreeSet};
use std::num::NonZeroU32;

use serde_json::Value;

use crate::declarations::constants::{CONCURRENCY_SETTING, IGNORE_AUDIT_FAILURES_SETTING};
use crate::declarations::models::{JobDefinition, PoolSlots, PoolUse};

/// The pools a declaration takes, keyed by name.
pub(crate) type DeclaredPools<'a> = (&'a str, &'a BTreeMap<String, PoolSlots>);

/// The caps of this server's launcher for the job's location and target, by pool.
pub(crate) type Caps = BTreeMap<String, NonZeroU32>;

/// Each pool `job` takes, with its slots, this server's limit, and the other declarations in `all` taking it.
pub(crate) fn pool_uses<W: Default + PartialEq>(
    (job_key, job): (&str, &JobDefinition<W>),
    all: &[DeclaredPools<'_>],
    caps: &Caps,
) -> Vec<PoolUse> {
    let mut uses: Vec<PoolUse> = Vec::new();
    for (pool, slots) in &job.pools {
        let cap = caps.get(pool).map(|cap| cap.get());
        let server_limit = cap.map_or(slots.limit.get(), |cap| cap.min(slots.limit.get()));
        uses.push(PoolUse {
            pool: pool.clone(),
            amount: slots.amount.get(),
            limit: slots.limit.get(),
            cap,
            server_limit,
            clamped: slots.amount.get() > server_limit,
            shared_with: sharing(pool, job_key, all),
        });
    }
    uses
}

/// The declarations in `all` other than `job_key` that take `pool`.
fn sharing(pool: &str, job_key: &str, all: &[DeclaredPools<'_>]) -> BTreeSet<String> {
    let mut shared: BTreeSet<String> = BTreeSet::new();
    for (other, pools) in all {
        if *other != job_key && pools.contains_key(pool) {
            shared.insert((*other).to_owned());
        }
    }
    shared
}

/// The job's own `ignore_audit_failures` setting, when it sets one.
pub(crate) fn ignores_audit_failures<W: Default + PartialEq>(
    job: &JobDefinition<W>,
) -> Option<bool> {
    job.settings
        .get(IGNORE_AUDIT_FAILURES_SETTING)
        .and_then(Value::as_bool)
}

/// The job's own `concurrency` setting, when it is a whole number.
pub(crate) fn run_concurrency<W: Default + PartialEq>(job: &JobDefinition<W>) -> Option<u64> {
    job.settings
        .get(CONCURRENCY_SETTING)
        .and_then(Value::as_u64)
}
