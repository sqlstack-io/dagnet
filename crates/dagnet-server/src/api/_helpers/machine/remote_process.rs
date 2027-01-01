//! The same report reader supervises local pipes and remote polls. Never reconstruct a lost process.
use crate::api::_helpers::machine::unauthorized::unauthorized;
use crate::api::models::{RemoteProcess, WorkerReport};
use crate::api::types::RemoteProcesses;
use crate::runs::main::liveness::observe_run::observe_run;
use crate::sandbox_workers::types::SupervisedRunProcess;
use crate::scheduler::models::{AssetChangeRequest, AssetClaim, AssetRunProcess, SchedulerState};
use dagnet_api::api::errors::ApiError;
use dagnet_auth::credentials::main::tokens::renew_claim_token::renew_claim_token;
use dagnet_control::{inventory::constants::SESSION_TTL, scheduler::models::SchedulerLease};
use dagnet_store::store::{
    errors::ControlError,
    main::query::query,
    models::{ControlStore, ControlTransaction, Parameter},
};
use serde_json::{Value, json};
use std::{collections::BTreeMap, io::Write, time::Instant};
use uuid::Uuid;

impl RemoteProcess {
    pub(super) fn register(
        processes: &RemoteProcesses,
        session: Uuid,
        (claim, payload): (AssetClaim, &Value),
        scheduler: SchedulerState,
    ) -> Result<(), ControlError> {
        let run = claim.request.run_id;
        let (mut process, _) = AssetRunProcess::with_report(claim)?;
        process.told.bind_launch(payload);
        let (sender, replies) = tokio::sync::mpsc::unbounded_channel();
        process.remote = true;
        process.output_warning =
            Some("Run output incomplete: output stays on the remote worker".into());
        process.replies = Some(sender.clone());
        process.placement = Some((session, scheduler));
        processes.lock().unwrap_or_else(|e| e.into_inner()).insert(
            run,
            Self {
                process,
                replies,
                renewed: Instant::now(),
                started: false,
            },
        );
        let weak = std::sync::Arc::downgrade(processes);
        tokio::spawn(async move {
            loop {
                tokio::select! {
                    () = sender.closed() => break,
                    () = tokio::time::sleep(SESSION_TTL) => {}
                }
                let Some(active) = weak.upgrade() else { break };
                let mut active = active.lock().unwrap_or_else(|e| e.into_inner());
                if active
                    .get(&run)
                    .is_some_and(|p| p.renewed.elapsed() >= SESSION_TTL)
                {
                    active.remove(&run);
                    break;
                }
            }
        });
        Ok(())
    }

    pub(super) async fn take_reports(
        mut tx: ControlTransaction,
        session: Uuid,
        processes: &RemoteProcesses,
        reports: &BTreeMap<Uuid, WorkerReport>,
    ) -> Result<(ControlTransaction, BTreeMap<Uuid, Self>), ApiError> {
        let owned;
        (tx, owned) = query(
            tx,
            "SELECT run_id FROM {prefix}runs WHERE sandbox_worker_session_id=$1",
            vec![Parameter::Id(session)],
        )
        .await?;
        if owned.len() != reports.len() {
            return Err(unauthorized());
        }
        for (&run, report) in reports {
            let active;
            (tx, active) =
                renew_claim_token(tx, (session, run, report.claim_id), &report.run_token).await?;
            if !active {
                return Err(unauthorized());
            }
        }
        let mut registry = processes.lock().unwrap_or_else(|e| e.into_inner());
        let mut active: BTreeMap<Uuid, Self> = Default::default();
        for run in reports.keys() {
            let process = registry.remove(run).ok_or_else(unauthorized)?;
            active.insert(*run, process);
        }
        Ok((tx, active))
    }

    pub(super) async fn update(
        &mut self,
        (store, leader): (&ControlStore, &SchedulerLease),
        report: WorkerReport,
    ) -> Result<Value, ControlError> {
        let process = &mut self.process;
        let run = process.claim.request.run_id;
        if !self.started {
            process
                .claim
                .progress((store, leader), None, "", &Default::default())
                .await?;
            self.started = true;
        }
        let state = observe_run::<AssetChangeRequest>(store, run).await?;
        let file = process
            .report
            .as_mut()
            .ok_or_else(|| ControlError::Invalid("Missing worker report".into()))?;
        if report.data.len() > 256 * 1024
            || file.metadata()?.len() + report.data.len() as u64 > process.told.read + 256 * 1024
        {
            return Err(ControlError::Invalid(
                "Worker report exceeds the poll limit".into(),
            ));
        }
        file.write_all(report.data.as_bytes())?;
        process.binding_failed.extend(report.binding_failed);
        process.cleanup_failed.extend(report.cleanup_failed);
        process.report_progress((store, leader)).await?;
        if let Some(code) = report.exit {
            process.exit = Some(dagnet_cli::run_processes::models::RunProcessExit::Code(
                code,
            ));
            process
                .report_end((store, leader), &state, "Remote run process exited")
                .await?;
            return Ok(json!({"ended":true}));
        }
        let mut replies: Vec<Value> = Vec::new();
        while let Ok(line) = self.replies.try_recv() {
            replies.push(
                serde_json::from_slice(&line)
                    .map_err(|error| ControlError::Invalid(error.to_string()))?,
            );
        }
        self.renewed = Instant::now();
        Ok(
            json!({"stop":state.cancel_requested_at.is_some() || process.told.broken.is_some(),"replies":replies}),
        )
    }
}
