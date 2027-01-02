use crate::run_process::models::RunObservation;
use crate::sandbox_workers::models::StoppingRunProcess;
use dagnet_cli::run_processes::models::RunProcessExit;
use dagnet_control::scheduler::models::SchedulerLease;
use dagnet_store::store::errors::ControlError;
use dagnet_store::store::models::ControlStore;
use std::future::Future;

pub(super) type AssetHost = (
    Option<crate::run_output::models::OutputStore>,
    Option<(uuid::Uuid, crate::scheduler::models::SchedulerState)>,
);
pub(super) type RunProcessOutput<C> = (AssetHost, fn(&mut C, AssetHost));

/// A scheduler holds the claim until its run process exits or a live container passes to the next leader.
pub trait SupervisedRunProcess: Send + Sized {
    /// Container name prefix and label namespace. Hosts without Docker never remove containers.
    const DOCKER_IDENTITY: Option<(&'static str, &'static str)> = None;
    fn container_removal(
        _store: &ControlStore,
        _scope: (uuid::Uuid, &str),
        _identity: (uuid::Uuid, uuid::Uuid),
    ) -> impl Future<Output = Result<crate::sandbox_workers::models::Removal, ControlError>> + Send
    {
        async { Ok(crate::sandbox_workers::models::Removal::Keep) }
    }
    const RUN_PROCESS_NAMES: dagnet_process::ownership::models::RunProcessNames;
    const SNAPSHOT_FILES_DIRECTORY: &'static str;
    fn advance(
        session: (&ControlStore, &SchedulerLease),
        scope: crate::sandbox_workers::models::SandboxWorkerScope<'_>,
        eligible: &std::collections::BTreeSet<(uuid::Uuid, String)>,
    ) -> impl Future<Output = Result<(), ControlError>> + Send;
    fn next(
        session: (&ControlStore, &SchedulerLease),
        scope: crate::sandbox_workers::models::SandboxWorkerScope<'_>,
        eligible: &std::collections::BTreeSet<(uuid::Uuid, String)>,
    ) -> impl Future<Output = Result<Option<Self::Claim>, ControlError>> + Send;
    fn pending(claim: Self::Claim) -> Self;
    fn launch(
        &mut self,
        session: (&ControlStore, &SchedulerLease),
        location: (crate::sandbox_workers::models::SandboxWorker<'_>, &str),
    ) -> impl Future<Output = Result<crate::sandbox_workers::models::LaunchResult, ControlError>> + Send;
    type Claim: crate::runs::types::RunProcessClaim + serde::de::DeserializeOwned + Send;
    fn claim(&self) -> &Self::Claim;
    fn prepare(
        location: &crate::sandbox_workers::models::DockerSandboxWorker,
        claim: &Self::Claim,
    ) -> Result<crate::sandbox_workers::models::DockerRunProcess, ControlError>;
    fn recovered(
        claim: Self::Claim,
        child: Option<crate::sandbox_workers::models::RunProcessChild>,
    ) -> Self;
    type Event: crate::runs::types::StopEvent;
    fn run_process(&mut self) -> StoppingRunProcess<'_>;
    /// Unblock requests that will no longer receive a reply once polling stops.
    fn close_replies(&mut self) {}
    fn record_exit(&mut self, exit: Option<RunProcessExit>);
    fn record_signal(
        &self,
        session: (&ControlStore, Option<&SchedulerLease>),
        state: &RunObservation,
        signal: crate::run_process::models::RunProcessSignal,
    ) -> impl Future<Output = ()> + Send;
    fn relaunch(
        &mut self,
        session: (&ControlStore, &SchedulerLease),
        locations: (&crate::sandbox_workers::models::SandboxWorkers, &str),
        state: &RunObservation,
    ) -> impl Future<Output = Result<bool, ControlError>> + Send;
    fn resume_launch(
        &mut self,
        session: (&ControlStore, &SchedulerLease),
    ) -> impl Future<Output = Result<bool, ControlError>> + Send;
    fn report_launch(
        &mut self,
        store: &ControlStore,
        lease: Option<&SchedulerLease>,
    ) -> impl Future<Output = Result<(), ControlError>> + Send;
    fn report_end(
        &mut self,
        session: (&ControlStore, &SchedulerLease),
        state: &RunObservation,
        event: &str,
    ) -> impl Future<Output = Result<(), ControlError>> + Send;
    /// What the running run process has told since the last poll, such as each node's start and finish; nothing unless the run process tells as it goes.
    fn report_progress(
        &mut self,
        _session: (&ControlStore, &SchedulerLease),
    ) -> impl Future<Output = Result<(), ControlError>> + Send {
        async { Ok(()) }
    }
}
