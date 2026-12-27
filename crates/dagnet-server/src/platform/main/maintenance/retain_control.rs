//! The control database keeps a finished run, its node statuses and its scheduler events for `run_summary_days`, the scheduler's events that name no kept run for `scheduler_event_days`, and the servers' check-ins for `heartbeat_days`.

use chrono::TimeDelta;

use crate::platform::_helpers::retention::{delete_expired_runs, drain_step, event_page};
use crate::platform::constants::{SCHEDULER_EVENTS, SERVER_HEARTBEATS};
use crate::platform::models::ControlRetention;
use dagnet_store::store::errors::ControlError;
use dagnet_store::store::main::write::write;
use dagnet_store::store::models::{ControlStore, Parameter};

/// How many runs went. `host_tables` names, as SQL such as `{prefix}run_statements`, the host's tables whose rows name a run by `run_id`. Each page commits by itself, so a repeated or interrupted pass finds only what is left; a run whose output is still stored waits for output retention.
pub async fn retain_control(
    store: &ControlStore,
    retention: ControlRetention,
    host_tables: &[&str],
) -> Result<usize, ControlError> {
    let mut deleted = 0;
    loop {
        let page = write(store, |transaction| {
            delete_expired_runs(transaction, (retention.run_summary_days, host_tables))
        })
        .await?;
        if page == 0 {
            break;
        }
        deleted += page;
        tokio::task::yield_now().await;
    }
    drain_step(
        store,
        (
            "pruning scheduler events",
            &event_page(store, SCHEDULER_EVENTS),
        ),
        |now| {
            vec![Parameter::Time(
                now - TimeDelta::days(i64::from(retention.scheduler_event_days)),
            )]
        },
    )
    .await?;
    drain_step(
        store,
        (
            "pruning server heartbeats",
            &event_page(store, SERVER_HEARTBEATS),
        ),
        |now| {
            vec![Parameter::Time(
                now - TimeDelta::days(i64::from(retention.heartbeat_days)),
            )]
        },
    )
    .await?;
    Ok(deleted)
}
