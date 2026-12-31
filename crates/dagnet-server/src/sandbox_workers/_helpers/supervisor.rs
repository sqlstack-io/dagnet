//! One scheduler owns all local and container run processes through leadership changes.
use crate::declarations::models::ServerJobConcurrencyCaps;
use crate::runs::types::{AdmissionRequest, RunProcessClaim};
use crate::sandbox_workers::constants::{DEFAULT_UNUSED_ENVIRONMENT_HOURS, SLOW_SCHEDULER_CYCLE};
use crate::sandbox_workers::models::{LaunchResult, RunProcesses, SandboxWorker, SandboxWorkers};
use crate::sandbox_workers::types::SupervisedRunProcess;
use crate::scheduler::models::SchedulerCycle;
use dagnet_control::scheduler::constants::RENEW_INTERVAL_SECONDS;
use dagnet_control::scheduler::main::renew_lease::renew_lease;
use dagnet_control::scheduler::models::SchedulerLease;
use dagnet_store::store::errors::ControlError;
use dagnet_store::store::models::ControlStore;
use std::io::Write;
use std::time::{Duration, Instant};
impl RunProcesses<crate::scheduler::models::AssetRunProcess> {
    pub fn with_asset_host(
        mut self,
        store: Option<crate::run_output::models::OutputStore>,
        placement: Option<(uuid::Uuid, crate::scheduler::models::SchedulerState)>,
    ) -> Self {
        self.output = Some(((store, placement), |run_process, (output, placement)| {
            run_process.output = output;
            run_process.placement = placement;
        }));
        self
    }
}
impl<C> RunProcesses<C> {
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
    /// Keep a run process environment `hours` after a run last started from it, instead of a day.
    pub fn with_unused_environment_hours(mut self, hours: u16) -> Self {
        self.unused_environment_hours = hours;
        self
    }
    pub fn configuration(&self) -> &SandboxWorkers {
        &self.configuration
    }
}
impl<C> RunProcesses<C> {
    /// Each sandbox worker's `job_concurrency_caps`, by its resolved location and target.
    pub fn job_concurrency_caps(&self) -> ServerJobConcurrencyCaps {
        ServerJobConcurrencyCaps {
            sandbox_workers: self
                .configuration
                .locations()
                .map(|sandbox_worker| {
                    let scope = sandbox_worker.scope();
                    (
                        (scope.location_id, scope.target.to_owned()),
                        scope.job_concurrency_caps.clone(),
                    )
                })
                .collect(),
        }
    }
}

impl<C: SupervisedRunProcess> crate::scheduler::types::RunSandboxWorker for RunProcesses<C> {
    async fn poll(
        &mut self,
        store: &ControlStore,
        lease: Option<&SchedulerLease>,
    ) -> Result<(), ControlError> {
        if let Some(lease) = lease {
            let mut eligible = self.configuration.dispatch_scopes();
            if self.output.is_some() {
                let local = eligible.clone();
                let tx = dagnet_store::store::main::begin::begin(
                    store,
                    dagnet_store::store::models::TransactionMode::Read,
                )
                .await?;
                let now = tx.now;
                let (tx, scopes) = dagnet_store::store::main::query::query(tx,
                    "SELECT DISTINCT location_id,target FROM {prefix}sandbox_worker_sessions WHERE principal_id IS NOT NULL AND expires_at>$1 \
                     UNION SELECT location_id,target FROM {prefix}runs WHERE kind='group' AND status='running'",
                    vec![dagnet_store::store::models::Parameter::Time(now)]).await?;
                dagnet_store::store::main::commit::commit(tx).await?;
                for row in scopes {
                    let scope = serde_json::from_value(serde_json::json!([
                        row["location_id"],
                        row["target"]
                    ]))
                    .map_err(|error| ControlError::Schema(error.to_string()))?;
                    eligible.insert(scope);
                }
                for (location, target) in eligible.difference(&local) {
                    crate::runs::main::execution::advance_groups::advance_groups::<
                        crate::scheduler::models::AssetRunHost,
                    >(
                        store,
                        lease,
                        (
                            &Default::default(),
                            crate::runs::models::RunDispatch {
                                scope: Some((*location, target)),
                                eligible: Some(&eligible),
                            },
                        ),
                    )
                    .await?;
                }
            }
            for location in self.configuration.locations() {
                self.entering("advancing job groups", Some(lease));
                let scope = location.scope();
                C::advance((store, lease), scope, &eligible).await?;
            }
            self.recovered_epoch = Some(
                crate::sandbox_workers::main::_recover_run_processes::recover_run_processes(
                    (&self.configuration, C::RUN_PROCESS_NAMES),
                    (&mut self.active, self.recovered_epoch),
                    (store, lease),
                )
                .await?,
            );
            self.snapshot_files.1 =
                crate::sandbox_workers::main::_prune_run_process_snapshots::prune_run_process_snapshots(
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
        let before = self.active.len();
        crate::sandbox_workers::main::_poll_run_processes::poll_run_processes(
            (&mut self.active, self.max_cancel_grace),
            (&self.configuration, &self.control_variable),
            (store, lease),
        )
        .await?;
        let Some(lease) = lease else {
            return Ok(());
        };
        for worker in &mut self.configuration.docker {
            worker.clean_finished::<C>(store, before > self.active.len());
        }
        self.launch_available(store, lease).await
    }

    fn warning(&self) -> Option<&'static str> {
        use std::sync::atomic::Ordering::Relaxed;
        let workers = &self.configuration.docker;
        if workers.iter().any(|worker| {
            worker
                .failed_claim
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .is_some()
        }) {
            Some(
                "Container launch failed; waiting for a successful launch at the affected location",
            )
        } else if workers.iter().any(|worker| worker.backlog.load(Relaxed)) {
            Some(
                "At least 32 finished worker containers remain at a location; check cleanup and retention",
            )
        } else {
            None
        }
    }

    /// Never release claims until children have physically stopped, even if shutdown loses its fence.
    async fn shutdown(
        &mut self,
        store: &ControlStore,
        lease: Option<&SchedulerLease>,
    ) -> Result<(), ControlError> {
        crate::sandbox_workers::main::_shutdown_run_processes::shutdown_run_processes(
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

impl<C: SupervisedRunProcess> RunProcesses<C> {
    /// Whether run processes start through the Docker or Podman API, whose health the server reports.
    pub fn uses_container_api(&self) -> bool {
        !self.configuration.docker.is_empty()
    }
}

impl<C: SupervisedRunProcess> RunProcesses<C> {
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
                .filter(|run_process| {
                    run_process.claim().request().admission().location_id == scope.location_id
                        && run_process.claim().request().admission().target == scope.target
                })
                .count();
            if running < scope.slots.get()
                && let SandboxWorker::Docker(docker) = location
            {
                docker.reachable().await?;
            }
            for _ in running..scope.slots.get() {
                crate::scheduler::types::RunSandboxWorker::entering(
                    self,
                    "dispatching a run process",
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
