//! Keep leadership alive while reaping children, then release only successfully reported claims; a running container's claim, and that of a launch interrupted before its container started, stay for the next leader.

use std::io::Write;
use std::time::{Duration, Instant};

use dagnet_control::scheduler::constants::RENEW_INTERVAL_SECONDS;
use dagnet_control::scheduler::main::renew_lease::renew_lease;
use dagnet_control::scheduler::models::SchedulerLease;

use dagnet_store::store::errors::ControlError;
use dagnet_store::store::models::ControlStore;

use crate::runs::main::liveness::observe_run::observe_run;

use crate::sandbox_workers::models::TaskProcessChild;
use crate::sandbox_workers::types::SupervisedTaskProcess;
use dagnet_cli::task_processes::models::TaskProcessExit;

pub(in crate::sandbox_workers) async fn shutdown_task_processes<C: SupervisedTaskProcess>(
    (active, max_cancel_grace): (&mut Vec<C>, Duration),
    store: &ControlStore,
    lease: Option<&SchedulerLease>,
) -> Result<(), ControlError> {
    let mut retrying = false;
    let mut renew = tokio::time::interval(Duration::from_secs(RENEW_INTERVAL_SECONDS));
    let mut renewed = Instant::now();
    for claim in active.iter_mut() {
        if let Err(error) = claim.task_process().signal_stop().await {
            drop(writeln!(
                std::io::stderr().lock(),
                "Could not signal a task process to stop: {error}"
            ));
        }
    }
    while !active.is_empty() {
        let failure;
        (failure, renewed) =
            shutdown_pass((active, max_cancel_grace), (store, lease), renewed).await;
        if let Some(error @ ControlError::Fenced(_)) = failure {
            return Err(error);
        }
        if failure.is_some() {
            if !retrying {
                drop(writeln!(
                    std::io::stderr().lock(),
                    "Retrying task process shutdown publication or physical observation; claims remain owned"
                ));
                retrying = true;
            }
            tokio::select! {
                _ = tokio::time::sleep(Duration::from_secs(1)) => {},
                _ = renew.tick(), if lease.is_some() => {
                    if let Some(lease) = lease
                        && matches!(renew_lease(store, lease).await, Err(ControlError::Fenced(_)))
                    {
                        return Err(ControlError::Fenced(None));
                    }
                }
            }
        }
    }
    if retrying {
        drop(writeln!(
            std::io::stderr().lock(),
            "Task process shutdown recovered; stopped claims released and live containers remain recoverable"
        ));
    }
    Ok(())
}

/// One reverse pass keeps unfinished claims in place for another attempt.
async fn shutdown_pass<C: SupervisedTaskProcess>(
    (active, max_cancel_grace): (&mut Vec<C>, Duration),
    (store, lease): (&ControlStore, Option<&SchedulerLease>),
    mut renewed: Instant,
) -> (Option<ControlError>, Instant) {
    let mut failure = None;
    for index in (0..active.len()).rev() {
        if renewed.elapsed() >= Duration::from_secs(RENEW_INTERVAL_SECONDS)
            && let Some(lease) = lease
        {
            if let Err(error) = renew_lease(store, lease).await {
                failure = Some(error);
            }
            renewed = Instant::now();
        }
        if let Err(error) = active[index].report_launch(store, lease).await {
            if matches!(error, ControlError::Fenced(_)) {
                failure = Some(error);
            } else {
                failure.get_or_insert(error);
            }
            continue;
        }
        let task_process = active[index].task_process();
        if let Some(TaskProcessChild::Docker(child)) = task_process.child.as_ref() {
            match child.try_wait().await {
                Ok(None) => {
                    active.swap_remove(index);
                    continue;
                }
                Ok(exit @ Some(TaskProcessExit::Absent)) => {
                    let run_id = task_process.run_id;
                    match observe_run::<C::Event>(store, run_id).await {
                        Ok(state) if task_process.interrupted(exit, &state) => {
                            active.swap_remove(index);
                            continue;
                        }
                        Ok(_) => active[index].record_exit(exit),
                        Err(error) => {
                            failure.get_or_insert(error);
                            continue;
                        }
                    }
                }
                Ok(exit) => active[index].record_exit(exit),
                Err(error) => {
                    failure.get_or_insert(error);
                    continue;
                }
            }
        }
        match finish_shutdown(&mut active[index], store, (lease, max_cancel_grace)).await {
            Ok(()) => {
                active.swap_remove(index);
            }
            Err(ControlError::Fenced(step)) => failure = Some(ControlError::Fenced(step)),
            Err(error) => {
                failure.get_or_insert(error);
            }
        }
    }
    (failure, renewed)
}

async fn finish_shutdown<C: SupervisedTaskProcess>(
    claim: &mut C,
    store: &ControlStore,
    (lease, max_cancel_grace): (Option<&SchedulerLease>, Duration),
) -> Result<(), ControlError> {
    let mut task_process = claim.task_process();
    let run_id = task_process.run_id;
    if let Some(exit) = task_process
        .reap::<C::Event>(Some(store), (lease, max_cancel_grace))
        .await?
    {
        claim.record_exit(Some(exit));
    }
    let state = observe_run::<C::Event>(store, run_id).await?;
    if !state.status.is_terminal() {
        let lease = lease.ok_or(ControlError::Fenced(None))?;
        claim
            .report_end(
                (store, lease),
                &state,
                crate::sandbox_workers::constants::UNREPORTED_END_KEYS[1],
            )
            .await?;
    }
    Ok(())
}
