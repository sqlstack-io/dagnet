//! Observe physical exits even without leadership. Only a fenced scheduler can resume a launch or publish its end.
use crate::run_process::main::kill_due::kill_due;
use crate::run_process::models::{RunObservation, RunProcessSignal};
use crate::runs::main::liveness::observe_run::observe_run;
use crate::sandbox_workers::constants::UNREPORTED_END_KEYS;
use crate::sandbox_workers::models::SandboxWorkers;
use crate::sandbox_workers::types::SupervisedRunProcess;
use dagnet_cli::run_processes::main::exited::exited;
use dagnet_control::scheduler::constants::RENEW_INTERVAL_SECONDS;
use dagnet_control::scheduler::main::entering::entering;
use dagnet_control::scheduler::main::renew_lease::renew_lease;
use dagnet_control::scheduler::models::SchedulerLease;
use dagnet_store::store::errors::ControlError;
use dagnet_store::store::models::ControlStore;
use std::io::Write;
use std::time::{Duration, Instant};

pub(in crate::sandbox_workers) async fn poll_run_processes<C: SupervisedRunProcess>(
    (active, max_cancel_grace): (&mut Vec<C>, Duration),
    locations: (&SandboxWorkers, &str),
    (store, lease): (&ControlStore, Option<&SchedulerLease>),
) -> Result<(), ControlError> {
    let mut renewed = Instant::now();
    for index in (0..active.len()).rev() {
        entering("inspecting a run process", lease);
        if renewed.elapsed() >= Duration::from_secs(RENEW_INTERVAL_SECONDS)
            && let Some(lease) = lease
        {
            renew_lease(store, lease).await?;
            renewed = Instant::now();
        }
        if inspect_run_process(
            (&mut active[index], max_cancel_grace),
            locations,
            (store, lease),
        )
        .await?
        {
            active.swap_remove(index);
        }
    }
    Ok(())
}

/// A true result releases supervision, including a launch left for the next leader.
async fn inspect_run_process<C: SupervisedRunProcess>(
    (claim, grace): (&mut C, Duration),
    locations: (&SandboxWorkers, &str),
    (store, lease): (&ControlStore, Option<&SchedulerLease>),
) -> Result<bool, ControlError> {
    let run_process = claim.run_process();
    let run_id = run_process.run_id;
    let mut state = observe_run::<C::Event>(store, run_id).await?;
    use crate::groups::models::RunStatus;
    if matches!(
        state.status,
        RunStatus::Running | RunStatus::Success | RunStatus::Warn | RunStatus::Unresponsive
    ) && let Some(crate::sandbox_workers::models::RunProcessChild::Docker(child)) =
        run_process.child.as_ref()
    {
        child.confirm_launch();
    }
    if run_process.relaunch.is_some() {
        let Some(lease) = lease else { return Ok(false) };
        return claim.relaunch((store, lease), locations, &state).await;
    }
    let exit = match run_process.child.as_mut() {
        Some(child) => child.try_wait().await?,
        None => None,
    };
    if run_process.interrupted(exit, &state) {
        let Some(lease) = lease else { return Ok(true) };
        return claim.resume_launch((store, lease)).await;
    }
    if !run_process.exited
        && let Some(exit) = exit
    {
        drop(writeln!(
            std::io::stderr().lock(),
            "Run process for run {} {}",
            run_id,
            exited(exit)
        ));
    }
    claim.record_exit(exit);
    if stop_if_due((claim, grace), (store, lease), &state).await? {
        state = observe_run::<C::Event>(store, run_id).await?;
    }
    let run_process = claim.run_process();
    if !run_process.exited && run_process.child.is_some() {
        if let Some(lease) = lease
            && !state.status.is_terminal()
        {
            claim.report_progress((store, lease)).await?;
        }
        return Ok(false);
    }
    if !state.status.is_terminal() {
        let Some(lease) = lease else { return Ok(false) };
        claim.report_launch(store, Some(lease)).await?;
        claim.report_progress((store, lease)).await?;
        claim
            .report_end((store, lease), &state, UNREPORTED_END_KEYS[0])
            .await?;
    }
    Ok(true)
}

/// Refresh the observation after a kill, since the run process may have reported its own end.
async fn stop_if_due<C: SupervisedRunProcess>(
    (claim, grace): (&mut C, Duration),
    session: (&ControlStore, Option<&SchedulerLease>),
    state: &RunObservation,
) -> Result<bool, ControlError> {
    let run_process = claim.run_process();
    if run_process.exited {
        return Ok(false);
    }
    let Some(child) = run_process.child.as_mut() else {
        return Ok(false);
    };
    if run_process.stopping.is_none()
        && let Some(cause) = state.stop_reason(run_process.relaunched_at)
    {
        drop(writeln!(
            std::io::stderr().lock(),
            "Stopping run process for run {}: {cause}",
            run_process.run_id
        ));
        child.terminate().await?;
        *run_process.stopping = Some((Instant::now(), cause));
        Box::pin(claim.record_signal(session, state, RunProcessSignal::Terminate)).await;
    }
    let run_process = claim.run_process();
    let remaining = state.stopping_until.map_or(Duration::ZERO, |until| {
        (until - state.observed_at).to_std().unwrap_or_default()
    });
    if !state.force_cancel_requested
        && !run_process
            .stopping
            .is_some_and(|(at, _)| kill_due(at.elapsed(), remaining, grace))
    {
        return Ok(false);
    }
    *run_process.forced |= state.force_cancel_requested;
    if let Some(child) = run_process.child.as_mut() {
        child.kill().await?;
    }
    if !*run_process.killed {
        *run_process.killed = true;
        Box::pin(claim.record_signal(session, state, RunProcessSignal::Kill)).await;
    }
    if let Some(child) = claim.run_process().child.as_mut() {
        let exit = child.try_wait().await?;
        claim.record_exit(exit);
    }
    Ok(true)
}
