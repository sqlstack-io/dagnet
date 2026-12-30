//! A new leader resumes supervising pinned containers without relaunching their execution.

use std::collections::BTreeSet;
use std::io::Write;

use crate::runs::main::claims::list_run_claims::list_run_claims;
use dagnet_control::scheduler::main::renew_lease::renew_lease;
use dagnet_control::scheduler::models::SchedulerLease;
use dagnet_store::store::errors::ControlError;
use dagnet_store::store::models::ControlStore;

use dagnet_process::ownership::main::recover_run_process::recover_run_process;

use crate::runs::types::{AdmissionRequest, RunProcessClaim};
use crate::sandbox_workers::models::{RunProcessChild, SandboxWorker, SandboxWorkers};
use crate::sandbox_workers::types::SupervisedRunProcess;
use dagnet_process::ownership::models::RunProcessNames;
pub(in crate::sandbox_workers) async fn recover_run_processes<C: SupervisedRunProcess>(
    (configuration, names): (&SandboxWorkers, RunProcessNames),
    (active, recovered_epoch): (&mut Vec<C>, Option<i64>),
    (store, lease): (&ControlStore, &SchedulerLease),
) -> Result<i64, ControlError> {
    if recovered_epoch == Some(lease.epoch) {
        return Ok(lease.epoch);
    }
    let mut known: BTreeSet<_> = active
        .iter()
        .map(|run_process| run_process.claim().claim_id())
        .collect();
    for location in configuration.locations() {
        let scope = location.scope();
        let mut after = None;
        loop {
            dagnet_control::scheduler::main::entering::entering(
                "recovering a page of run processes",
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
                adopt_run_process((active, claim), (location, names), (store, lease)).await?;
            }
        }
    }
    Ok(lease.epoch)
}

fn recover_child<C: SupervisedRunProcess>(
    location: SandboxWorker<'_>,
    claim: &C::Claim,
    names: RunProcessNames,
) -> Result<Option<RunProcessChild>, ControlError> {
    Ok(match location {
        SandboxWorker::Local(location) => Some(RunProcessChild::RecoveredLocal(
            recover_run_process(&location.claim(claim.claim_id(), names))?,
        )),
        SandboxWorker::Docker(location) => match C::prepare(location, claim) {
            Ok(child) => Some(RunProcessChild::Docker(child)),
            Err(ControlError::Invalid(_)) => None,
            Err(error) => return Err(error),
        },
    })
}

/// Retain the claim before publication so a failed write can be retried during shutdown.
async fn adopt_run_process<C: SupervisedRunProcess>(
    (active, claim): (&mut Vec<C>, C::Claim),
    (location, names): (SandboxWorker<'_>, RunProcessNames),
    (store, lease): (&ControlStore, &SchedulerLease),
) -> Result<(), ControlError> {
    let child = recover_child::<C>(location, &claim, names)?;
    drop(writeln!(
        std::io::stderr().lock(),
        "Run process supervision recovered for run {}",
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
