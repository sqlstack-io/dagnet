//! Launch one project interpreter per claim. The location publisher has no claim authority.
use crate::run_process::models::{RunObservation, RunProcessSignal};
use crate::runs::main::execution::advance_groups::advance_groups;
use crate::runs::main::groups::member_inputs::member_inputs;
use crate::runs::models::RunDispatch;
use crate::runs::models::RunOutcome;
use crate::sandbox_workers::{
    models::{
        DockerRunProcess, DockerSandboxWorker, LaunchResult, LocalSpawn, RunProcessChild,
        SandboxWorker, SandboxWorkerScope, SandboxWorkers, StoppingRunProcess,
    },
    types::SupervisedRunProcess,
};
use crate::scheduler::models::AssetRunHost;
use crate::scheduler::models::{AssetChangeRequest, AssetClaim, AssetRunProcess};
use dagnet_cli::run_processes::models::RunProcessExit;
use dagnet_control::scheduler::models::SchedulerLease;
use dagnet_process::ownership::models::RunProcessNames;
use dagnet_store::store::{
    errors::ControlError,
    main::{begin::begin, commit::commit, read_records::read_records},
    models::{ControlStore, Parameter, TransactionMode},
};
use serde_json::{Value, json};
use std::collections::BTreeSet;
use uuid::Uuid;

impl AssetClaim {
    pub(crate) async fn launch_inputs(
        &self,
        session: (&ControlStore, &SchedulerLease),
        scope: (Uuid, &str),
        placement: bool,
    ) -> Result<Option<Value>, ControlError> {
        let run = &self.request;
        let rows:Vec<Value>=read_records(session.0,"SELECT p.source,r.claimed_at FROM {prefix}publications p JOIN {prefix}snapshots s ON s.snapshot_id=p.snapshot_id JOIN {prefix}runs r ON r.snapshot_id=s.snapshot_id WHERE p.snapshot_id=$1 AND p.location_id=$2 AND p.target=$3 AND s.{prefix}version=$4 AND r.run_id=$5 AND r.worker_instance=$6",vec![Parameter::Id(run.snapshot_id),Parameter::Id(scope.0),Parameter::Text(scope.1.to_owned()),Parameter::Text(env!("CARGO_PKG_VERSION").into()),Parameter::Id(run.run_id),Parameter::Id(self.claim_id)]).await?;
        let Some(source) = rows.first() else {
            self.progress(
                session,
                Some(RunOutcome::Failed),
                "No compatible published snapshot",
                &Default::default(),
            )
            .await?;
            return Ok(None);
        };
        let read = begin(session.0, TransactionMode::Read).await?;
        let (upstream, attempts) = match member_inputs::<AssetRunHost>(read, run).await {
            Ok((transaction, upstream)) => {
                commit(transaction).await?;
                upstream
            }
            Err(error) => {
                self.progress(
                    session,
                    Some(RunOutcome::Failed),
                    &error.to_string(),
                    &Default::default(),
                )
                .await?;
                return Ok(None);
            }
        };
        let rebuild = if let Some(parent) = run.parent_run_id {
            !read_records::<Value>(session.0,
                "SELECT 1 AS moved FROM {prefix}runs r JOIN {prefix}runs prior ON prior.run_id=r.rerun_of_run_id \
                 WHERE r.parent_run_id=$1 AND prior.parent_run_id=$1 AND r.snapshot_id=$2 AND prior.snapshot_id<>$2 LIMIT 1",
                vec![Parameter::Id(parent), Parameter::Id(run.snapshot_id)]).await?.is_empty()
        } else {
            false
        };
        let mut request = json!(run);
        request["artifact_run_id"] = json!(Self::artifact_version(
            self.claim_id,
            &source["claimed_at"]
        )?);
        if placement {
            request["placement"] = json!(true);
        }
        if let Some(parent) = run.parent_run_id {
            if !rebuild {
                let read = begin(session.0, TransactionMode::Read).await?;
                let (read, outside) = self.group_inputs(read, None).await?;
                commit(read).await?;
                request["group_inputs"] = outside;
            }
            let mut inputs = json!({});
            for key in attempts.keys() {
                inputs[key] = Value::Null;
            }
            let results=read_records::<Value>(session.0,
                "SELECT n.run_id,n.node_name,n.source_version,n.snapshot_id FROM {prefix}node_results n \
                 JOIN {prefix}runs r ON r.run_id=n.run_id WHERE r.parent_run_id=$1 AND n.location_id=$2 AND n.target=$3",
                vec![Parameter::Id(parent),Parameter::Id(run.location_id),Parameter::Text(run.target.clone())]).await?;
            for row in results {
                let key = format!("asset:{}", row["node_name"].as_str().unwrap_or_default());
                if attempts
                    .get(&key)
                    .is_some_and(|id| row["run_id"] == id.to_string())
                    && (!rebuild || row["snapshot_id"] == run.snapshot_id.to_string())
                {
                    inputs[key] = row["source_version"].clone();
                }
            }
            request["member_versions"] = inputs;
            request["rebuild_inputs"] = json!(rebuild);
        }
        Ok(Some(
            json!({"run":request,"source":source["source"],"upstream":upstream}),
        ))
    }

    pub(super) fn artifact_version(id: Uuid, time: &Value) -> Result<Uuid, ControlError> {
        let at: chrono::DateTime<chrono::Utc> = serde_json::from_value(time.clone())
            .map_err(|error| ControlError::Invalid(error.to_string()))?;
        let mut entropy = [0; 10];
        entropy[..6].copy_from_slice(&id.as_bytes()[..6]);
        entropy[6..].copy_from_slice(&id.as_bytes()[12..]);
        Ok(
            uuid::Builder::from_unix_timestamp_millis(at.timestamp_millis() as u64, &entropy)
                .into_uuid(),
        )
    }

    pub fn build_command(
        (executable, directory): (&std::path::Path, &std::path::Path),
        (target, job): (&str, &str),
        payload: &Value,
    ) -> std::process::Command {
        let mut command = std::process::Command::new(executable);
        command
            .current_dir(directory)
            .args([
                "build",
                "--target",
                target,
                "--select",
                &format!("job:{}", job),
            ])
            .env("DAGNET_RUN_PROCESS_REQUEST", payload.to_string());
        for name in [
            "DAGNET_CONTROL_DATABASE_URL",
            "DAGNET_API_KEY",
            "DAGNET_LOCATION_TOKEN",
            "PYTHONPATH",
            "PYTHONHOME",
        ] {
            command.env_remove(name).env_remove(format!("{name}_FILE"));
        }
        command
    }
}

impl SupervisedRunProcess for AssetRunProcess {
    /// These ownership identifiers stay stable so a restarted server can stop an existing process.
    const RUN_PROCESS_NAMES: RunProcessNames = RunProcessNames {
        claim_env: "DAGNET_WORKER_CLAIM",
        job_prefix: "Local\\dagnet-worker-",
        lock_directory: ".dagnet/workers",
    };
    const SNAPSHOT_FILES_DIRECTORY: &'static str = ".dagnet/snapshots";
    type Claim = AssetClaim;
    type Event = AssetChangeRequest;
    fn claim(&self) -> &AssetClaim {
        &self.claim
    }
    /// Start queued group runs, end their members that can no longer run, and end each group run whose members have.
    async fn advance(
        (store, lease): (&ControlStore, &SchedulerLease),
        scope: SandboxWorkerScope<'_>,
        eligible: &BTreeSet<(Uuid, String)>,
    ) -> Result<(), ControlError> {
        advance_groups::<AssetRunHost>(
            store,
            lease,
            (
                scope.job_concurrency_caps,
                RunDispatch {
                    scope: Some((scope.location_id, scope.target)),
                    eligible: Some(eligible),
                },
            ),
        )
        .await
    }
    async fn next(
        session: (&ControlStore, &SchedulerLease),
        scope: SandboxWorkerScope<'_>,
        _: &BTreeSet<(Uuid, String)>,
    ) -> Result<Option<AssetClaim>, ControlError> {
        AssetClaim::next(session, scope).await
    }
    fn pending(claim: AssetClaim) -> Self {
        Self::recovered(claim, None)
    }
    fn recovered(claim: AssetClaim, child: Option<RunProcessChild>) -> Self {
        Self {
            claim,
            remote: false,
            ownership: None,
            placement: None,
            replies: None,
            waiting: Default::default(),
            renewed: std::time::Instant::now(),
            held: Default::default(),
            cleanup: Default::default(),
            binding_failed: Default::default(),
            cleanup_failed: Default::default(),
            child,
            report: None,
            output: None,
            capture: None,
            output_warning: None,
            stopping: None,
            exit: None,
            forced: false,
            killed: false,
            told: Default::default(),
        }
    }
    fn run_process(&mut self) -> StoppingRunProcess<'_> {
        StoppingRunProcess {
            run_id: self.claim.request.run_id,
            child: &mut self.child,
            stopping: &mut self.stopping,
            exited: self.exit.is_some(),
            forced: &mut self.forced,
            killed: &mut self.killed,
            relaunched_at: None,
            relaunch: None,
        }
    }
    fn close_replies(&mut self) {
        self.replies = None;
    }
    fn record_exit(&mut self, exit: Option<RunProcessExit>) {
        self.exit = self.exit.or(exit)
    }
    async fn launch(
        &mut self,
        session: (&ControlStore, &SchedulerLease),
        (location, control): (SandboxWorker<'_>, &str),
    ) -> Result<LaunchResult, ControlError> {
        let SandboxWorker::Local(local) = location else {
            return Err(ControlError::Invalid(
                "Asset runs require a local sandbox worker".into(),
            ));
        };
        let run = &self.claim.request;
        let Some(payload) = self
            .claim
            .launch_inputs(
                session,
                (local.location_id, &local.target),
                self.placement.is_some(),
            )
            .await?
        else {
            return Ok(LaunchResult::Rejected);
        };
        self.told.bind_launch(&payload);
        let mut command = AssetClaim::build_command(
            (&local.executable, &local.project_dir),
            (&local.target, &run.job_key),
            &payload,
        );
        command
            .env_remove(control)
            .env_remove(format!("{control}_FILE"));
        let report = super::live_report::report_file()?;
        let child = LocalSpawn::prepare(
            command,
            &local.claim(self.claim.claim_id, Self::RUN_PROCESS_NAMES),
        )
        .and_then(|spawn| {
            spawn
                .with_output(report.try_clone()?, self.output.is_some(), true)
                .spawn()
        });
        match child {
            Ok(mut child) => {
                if self.placement.is_some() {
                    self.ownership = Some(
                        dagnet_process::ownership::main::recover_run_process::recover_run_process(
                            &local.claim(self.claim.claim_id, Self::RUN_PROCESS_NAMES),
                        )?,
                    );
                }
                self.replies = child.stdin.take().map(super::placement::replies);
                if let (Some(pipe), Some(output)) = (child.stderr.take(), self.output.take()) {
                    self.capture = Some(tokio::spawn(super::output::capture(
                        (session.0.clone(), output),
                        (run.run_id, self.claim.claim_id),
                        run.selection.clone(),
                        pipe,
                    )));
                }
                self.report = Some(report);
                self.child = Some(RunProcessChild::Local(child));
                self.claim
                    .progress(session, None, "", &Default::default())
                    .await?;
                Ok(LaunchResult::Started)
            }
            Err(error) => {
                self.claim
                    .progress(
                        session,
                        Some(RunOutcome::Failed),
                        &error.to_string(),
                        &Default::default(),
                    )
                    .await?;
                Ok(LaunchResult::Rejected)
            }
        }
    }
    async fn report_end(
        &mut self,
        session: (&ControlStore, &SchedulerLease),
        state: &RunObservation,
        event: &str,
    ) -> Result<(), ControlError> {
        if let Some(mut task) = self.capture.take() {
            self.output_warning =
                match tokio::time::timeout(std::time::Duration::from_secs(3), &mut task).await {
                    Ok(Ok(warning)) => warning,
                    Ok(Err(_)) => Some("Run output incomplete: capture stopped".into()),
                    Err(_) => {
                        task.abort();
                        Some("Run output incomplete: drain timed out".into())
                    }
                };
        }
        let report = self.outcomes();
        let invalid = report.as_ref().err().copied();
        let outcomes = report.unwrap_or_default();
        let result = if state.cancel_requested_at.is_some() {
            RunOutcome::Cancelled
        } else if self.exit.and_then(RunProcessExit::code) != Some(0)
            || invalid.is_some()
            || outcomes.values().any(|v| *v == RunOutcome::Failed)
        {
            RunOutcome::Failed
        } else if outcomes.values().any(|v| *v == RunOutcome::Warn) {
            RunOutcome::Warn
        } else {
            RunOutcome::Success
        };
        let reason = if result.succeeded() {
            ""
        } else if result == RunOutcome::Failed {
            invalid.unwrap_or(event)
        } else {
            event
        };
        let reason = [Some(reason), self.output_warning.as_deref()]
            .into_iter()
            .flatten()
            .filter(|part| !part.is_empty())
            .collect::<Vec<_>>()
            .join(". ");
        if !self.held.is_empty()
            && let Some(owner) = &self.ownership
        {
            while !dagnet_process::ownership::main::run_process_exited::run_process_exited(owner)? {
                tokio::time::sleep(std::time::Duration::from_millis(10)).await;
            }
        }
        for key in self.cleanup.keys().cloned().collect::<Vec<_>>() {
            self.clean_device(&key).await;
        }
        let mut reason = reason;
        for key in &self.binding_failed {
            reason.push_str(&format!(". Device binding failed for {key}"));
        }
        for key in &self.cleanup_failed {
            reason.push_str(&format!(". Device cleanup failed for {key}"));
        }
        self.update_capacity(session, Some(result)).await?;
        self.claim
            .progress(session, Some(result), &reason, &outcomes)
            .await
    }
    async fn report_progress(
        &mut self,
        session: (&ControlStore, &SchedulerLease),
    ) -> Result<(), ControlError> {
        self.project_told(session).await?;
        self.update_capacity(session, None).await
    }
    async fn record_signal(
        &self,
        _: (&ControlStore, Option<&SchedulerLease>),
        _: &RunObservation,
        signal: RunProcessSignal,
    ) {
        use std::io::Write;
        let _ = writeln!(
            std::io::stderr().lock(),
            "Run process {}: {signal:?}",
            self.claim.request.run_id
        );
    }
    async fn report_launch(
        &mut self,
        _: &ControlStore,
        _: Option<&SchedulerLease>,
    ) -> Result<(), ControlError> {
        Ok(())
    }
    fn prepare(_: &DockerSandboxWorker, _: &AssetClaim) -> Result<DockerRunProcess, ControlError> {
        Err(ControlError::Invalid(
            "Asset runs require a local sandbox worker".into(),
        ))
    }
    async fn relaunch(
        &mut self,
        _: (&ControlStore, &SchedulerLease),
        _: (&SandboxWorkers, &str),
        _: &RunObservation,
    ) -> Result<bool, ControlError> {
        Ok(false)
    }
    async fn resume_launch(
        &mut self,
        _: (&ControlStore, &SchedulerLease),
    ) -> Result<bool, ControlError> {
        Ok(false)
    }
}
