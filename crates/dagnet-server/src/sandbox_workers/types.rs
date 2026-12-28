use crate::sandbox_workers::models::StoppingTaskProcess;
use crate::task_process::models::RunObservation;
use dagnet_cli::task_processes::models::TaskProcessExit;
use dagnet_control::scheduler::models::SchedulerLease;
use dagnet_store::store::errors::ControlError;
use dagnet_store::store::models::ControlStore;
use std::future::Future;

pub(super) type TaskProcessOutput<C> = (
    crate::run_output::models::OutputStore,
    fn(&mut C, crate::run_output::models::OutputStore),
);

/// A scheduler holds the claim until its task process exits or a live container passes to the next leader.
pub trait SupervisedTaskProcess: Send + Sized {
    const TASK_PROCESS_NAMES: dagnet_process::ownership::models::TaskProcessNames;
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
    type Claim: crate::runs::types::TaskProcessClaim + serde::de::DeserializeOwned + Send;
    fn claim(&self) -> &Self::Claim;
    fn prepare(
        location: &crate::sandbox_workers::models::DockerSandboxWorker,
        claim: &Self::Claim,
    ) -> Result<crate::sandbox_workers::models::DockerTaskProcess, ControlError>;
    fn recovered(
        claim: Self::Claim,
        child: Option<crate::sandbox_workers::models::TaskProcessChild>,
    ) -> Self;
    type Event: crate::runs::types::StopEvent;
    fn task_process(&mut self) -> StoppingTaskProcess<'_>;
    fn record_exit(&mut self, exit: Option<TaskProcessExit>);
    fn record_signal(
        &self,
        session: (&ControlStore, Option<&SchedulerLease>),
        state: &RunObservation,
        signal: crate::task_process::models::TaskProcessSignal,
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
    /// What the running task process has told since the last poll, such as each node's start and finish; nothing unless the task process tells as it goes.
    fn report_progress(
        &mut self,
        _session: (&ControlStore, &SchedulerLease),
    ) -> impl Future<Output = Result<(), ControlError>> + Send {
        async { Ok(()) }
    }
}
