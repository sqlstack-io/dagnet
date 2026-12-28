//! A new leader resumes supervising pinned containers without relaunching their execution.

use std::collections::BTreeSet;
use std::io::Write;

use crate::runs::main::claims::list_run_claims::list_run_claims;
use dagnet_control::scheduler::main::renew_lease::renew_lease;
use dagnet_control::scheduler::models::SchedulerLease;
use dagnet_store::store::errors::ControlError;
use dagnet_store::store::models::ControlStore;

use dagnet_process::ownership::main::recover_task_process::recover_task_process;

use crate::runs::types::{AdmissionRequest, TaskProcessClaim};
use crate::sandbox_workers::models::{SandboxWorker, SandboxWorkers, TaskProcessChild};
use crate::sandbox_workers::types::SupervisedTaskProcess;
use dagnet_process::ownership::models::TaskProcessNames;
pub(in crate::sandbox_workers) async fn recover_task_processes<C: SupervisedTaskProcess>(
    (configuration, names): (&SandboxWorkers, TaskProcessNames),
    (active, recovered_epoch): (&mut Vec<C>, Option<i64>),
    (store, lease): (&ControlStore, &SchedulerLease),
) -> Result<i64, ControlError> {
    if recovered_epoch == Some(lease.epoch) {
        return Ok(lease.epoch);
    }
    let mut known: BTreeSet<_> = active
        .iter()
        .map(|task_process| task_process.claim().claim_id())
        .collect();
    for location in configuration.locations() {
        let scope = location.scope();
        let mut after = None;
        loop {
            dagnet_control::scheduler::main::entering::entering(
                "recovering a page of task processes",
                Some(lease),
            );
            renew_lease(store, lease).await?;
            let claims =
                list_run_claims::<C::Claim>(store, (scope.location_id, scope.target), after)
                    .await?;
            let Some(last) = claims.last() else {
                break;
            };
            after = Some(last.request().admission().run_id);
            for claim in claims {
                if !known.insert(claim.claim_id()) {
                    continue;
                }
                adopt_task_process((active, claim), (location, names), (store, lease)).await?;
            }
        }
    }
    Ok(lease.epoch)
}

fn recover_child<C: SupervisedTaskProcess>(
    location: SandboxWorker<'_>,
    claim: &C::Claim,
    names: TaskProcessNames,
) -> Result<Option<TaskProcessChild>, ControlError> {
    Ok(match location {
        SandboxWorker::Local(location) => Some(TaskProcessChild::RecoveredLocal(
            recover_task_process(&location.claim(claim.claim_id(), names))?,
        )),
        SandboxWorker::Docker(location) => match C::prepare(location, claim) {
            Ok(child) => Some(TaskProcessChild::Docker(child)),
            Err(ControlError::Invalid(_)) => None,
            Err(error) => return Err(error),
        },
    })
}

/// Retain the claim before publication so a failed write can be retried during shutdown.
async fn adopt_task_process<C: SupervisedTaskProcess>(
    (active, claim): (&mut Vec<C>, C::Claim),
    (location, names): (SandboxWorker<'_>, TaskProcessNames),
    (store, lease): (&ControlStore, &SchedulerLease),
) -> Result<(), ControlError> {
    let child = recover_child::<C>(location, &claim, names)?;
    drop(writeln!(
        std::io::stderr().lock(),
        "Task process supervision recovered for run {}",
        claim.request().admission().run_id
    ));
    let rejected = child.is_none();
    let index = active.len();
    active.push(C::recovered(claim, child));
    if rejected {
        active[index].report_launch(store, Some(lease)).await?;
    }
    Ok(())
}
