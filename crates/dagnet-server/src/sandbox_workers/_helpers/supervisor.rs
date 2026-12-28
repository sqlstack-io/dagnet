//! One scheduler owns all local and container task processes through leadership changes.
use crate::declarations::models::ServerPoolCaps;
use crate::runs::types::{AdmissionRequest, TaskProcessClaim};
use crate::sandbox_workers::constants::{DEFAULT_UNUSED_ENVIRONMENT_HOURS, SLOW_SCHEDULER_CYCLE};
use crate::sandbox_workers::models::{LaunchResult, SandboxWorker, SandboxWorkers, TaskProcesses};
use crate::sandbox_workers::types::SupervisedTaskProcess;
use crate::scheduler::models::SchedulerCycle;
use dagnet_control::scheduler::constants::RENEW_INTERVAL_SECONDS;
use dagnet_control::scheduler::main::renew_lease::renew_lease;
use dagnet_control::scheduler::models::SchedulerLease;
use dagnet_store::store::errors::ControlError;
use dagnet_store::store::models::ControlStore;
use std::io::Write;
use std::time::{Duration, Instant};
impl TaskProcesses<crate::scheduler::models::AssetTaskProcess> {
    pub fn with_output(mut self, store: crate::run_output::models::OutputStore) -> Self {
        self.output = Some((store, |task_process, output| {
            task_process.output = Some(output)
        }));
        self
    }
}
impl<C> TaskProcesses<C> {
    pub fn new(
        configuration: SandboxWorkers,
        control_variable: String,
        (days, max_cancel_grace): (u16, Duration),
    ) -> Self {
        Self {
            configuration,
            control_variable,
            active: Vec::new(),
            output: None,
            recovered_epoch: None,
            snapshot_files: (days, None),
            unused_environment_hours: DEFAULT_UNUSED_ENVIRONMENT_HOURS,
            max_cancel_grace,
        }
    }
    /// Keep a task process environment `hours` after a run last started from it, instead of a day.
    pub fn with_unused_environment_hours(mut self, hours: u16) -> Self {
        self.unused_environment_hours = hours;
        self
    }
    pub fn configuration(&self) -> &SandboxWorkers {
        &self.configuration
    }
}
impl<C> TaskProcesses<C> {
    /// Each sandbox worker's `pool_caps`, by its resolved location and target.
    pub fn pool_caps(&self) -> ServerPoolCaps {
        ServerPoolCaps {
            sandbox_workers: self
                .configuration
                .locations()
                .map(|sandbox_worker| {
                    let scope = sandbox_worker.scope();
                    (
                        (scope.location_id, scope.target.to_owned()),
                        scope.pool_caps.clone(),
                    )
                })
                .collect(),
        }
    }
}

impl<C: SupervisedTaskProcess> crate::scheduler::types::RunSandboxWorker for TaskProcesses<C> {
    async fn poll(
        &mut self,
        store: &ControlStore,
        lease: Option<&SchedulerLease>,
    ) -> Result<(), ControlError> {
        if let Some(lease) = lease {
            let eligible = self.configuration.dispatch_scopes();
            for location in self.configuration.locations() {
                self.entering("advancing job groups", Some(lease));
                let scope = location.scope();
                C::advance((store, lease), scope, &eligible).await?;
            }
            self.recovered_epoch = Some(
                crate::sandbox_workers::main::_recover_task_processes::recover_task_processes(
                    (&self.configuration, C::TASK_PROCESS_NAMES),
                    (&mut self.active, self.recovered_epoch),
                    (store, lease),
                )
                .await?,
            );
            self.snapshot_files.1 =
                crate::sandbox_workers::main::_prune_task_process_snapshots::prune_task_process_snapshots(
                    (&self.configuration, C::SNAPSHOT_FILES_DIRECTORY),
                    (
                        self.snapshot_files,
                        self.active
                            .is_empty()
                            .then_some(self.unused_environment_hours),
                    ),
                    (store, lease),
                )
                .await?;
        }
        crate::sandbox_workers::main::_poll_task_processes::poll_task_processes(
            (&mut self.active, self.max_cancel_grace),
            (&self.configuration, &self.control_variable),
            (store, lease),
        )
        .await?;
        let Some(lease) = lease else {
            return Ok(());
        };
        self.launch_available(store, lease).await
    }

    /// Never release claims until children have physically stopped, even if shutdown loses its fence.
    async fn shutdown(
        &mut self,
        store: &ControlStore,
        lease: Option<&SchedulerLease>,
    ) -> Result<(), ControlError> {
        crate::sandbox_workers::main::_shutdown_task_processes::shutdown_task_processes(
            (&mut self.active, self.max_cancel_grace),
            store,
            lease,
        )
        .await
    }

    fn cycled(&mut self, cycle: &SchedulerCycle) {
        let timings = &cycle.timings;
        if timings.total() >= SLOW_SCHEDULER_CYCLE {
            drop(writeln!(
                std::io::stderr().lock(),
                "Slow scheduler cycle: {} ms (lease {} ms, triggers {} ms, run monitor {} ms, tick cleanup {} ms, next due {} ms)",
                timings.total().as_millis(),
                timings.lease.as_millis(),
                timings.triggers.as_millis(),
                timings.monitor.as_millis(),
                timings.prune.as_millis(),
                timings.next_due.as_millis(),
            ));
        }
    }

    /// A claim whose commit outcome is unknown is adopted by the next recovery pass.
    fn retrying(&mut self, error: &ControlError) {
        let subject = match error {
            ControlError::SandboxWorker(_) => "Sandbox worker unavailable",
            ControlError::Fenced(_) => "Scheduler fenced",
            _ => "Control store unavailable",
        };
        if !matches!(error, ControlError::SandboxWorker(_)) {
            self.recovered_epoch = None;
        }
        drop(writeln!(
            std::io::stderr().lock(),
            "{subject}; the scheduler retries: {error}"
        ));
    }
}

impl<C: SupervisedTaskProcess> TaskProcesses<C> {
    /// Whether task processes start through the Docker or Podman API, whose health the server reports.
    pub fn uses_container_api(&self) -> bool {
        !self.configuration.docker.is_empty()
    }
}

impl<C: SupervisedTaskProcess> TaskProcesses<C> {
    async fn launch_available(
        &mut self,
        store: &ControlStore,
        lease: &SchedulerLease,
    ) -> Result<(), ControlError> {
        let mut renewed = Instant::now();
        let eligible = self.configuration.dispatch_scopes();
        for location in self.configuration.locations() {
            let scope = location.scope();
            let running = self
                .active
                .iter()
                .filter(|task_process| {
                    task_process.claim().request().admission().location_id == scope.location_id
                        && task_process.claim().request().admission().target == scope.target
                })
                .count();
            if running < scope.max_task_processes.get()
                && let SandboxWorker::Docker(docker) = location
            {
                docker.reachable().await?;
            }
            for _ in running..scope.max_task_processes.get() {
                crate::scheduler::types::RunSandboxWorker::entering(
                    self,
                    "dispatching a task process",
                    Some(lease),
                );
                if renewed.elapsed() >= Duration::from_secs(RENEW_INTERVAL_SECONDS) {
                    renew_lease(store, lease).await?;
                    renewed = Instant::now();
                }
                let Some(claim) = C::next((store, lease), scope, &eligible).await? else {
                    break;
                };
                drop(writeln!(
                    std::io::stderr().lock(),
                    "Run {} claimed",
                    claim.request().admission().run_id
                ));
                let index = self.active.len();
                self.active.push(C::pending(claim));
                if let Some((store, attach)) = &self.output {
                    attach(&mut self.active[index], store.clone());
                }
                match self.active[index]
                    .launch((store, lease), (location, &self.control_variable))
                    .await?
                {
                    LaunchResult::Started => {}
                    LaunchResult::Rejected => {
                        self.active.swap_remove(index);
                    }
                    LaunchResult::Unavailable { ended } => {
                        if ended {
                            self.active.swap_remove(index);
                        }
                        break;
                    }
                }
            }
        }
        Ok(())
    }
}
