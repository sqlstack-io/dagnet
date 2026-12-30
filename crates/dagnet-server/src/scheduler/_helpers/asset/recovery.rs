//! Expiry alone cannot prove that the last process on this host has stopped.
use crate::runs::main::claims::claim_id::claim_id;
use crate::sandbox_workers::{models::LocalSandboxWorker, types::SupervisedRunProcess};
use crate::scheduler::models::{
    AssetClaim, AssetRunProcess, LeaseUpdate, SchedulerState, StrandedNode,
};
use dagnet_control::inventory::models::NodeAttempt;
use dagnet_control::scheduler::main::acquire_lease::acquire_lease;
use dagnet_process::ownership::main::{
    recover_run_process::recover_run_process, run_process_exited::run_process_exited,
};
use dagnet_store::store::{
    errors::ControlError,
    main::{begin::begin, commit::commit, query_records::query_records},
    models::{ControlStore, Parameter, TransactionMode},
};
use uuid::Uuid;

impl AssetClaim {
    /// An expired remote session can never renew. End its runs without replaying them locally.
    pub(super) async fn expire_remote(
        store: &ControlStore,
        leader: &dagnet_control::scheduler::models::SchedulerLease,
    ) -> Result<(), ControlError> {
        let tx = begin(store, TransactionMode::Write).await?;
        let now = tx.now;
        let (mut tx, claims) = query_records::<Self>(tx,
            "SELECT r.worker_instance AS claim_id,r.request_json AS request FROM {prefix}runs r \
             JOIN {prefix}sandbox_worker_sessions s ON s.session_id=r.sandbox_worker_session_id \
             WHERE r.sandbox_worker_session_id IS NOT NULL AND s.expires_at<=$1 ORDER BY r.run_id LIMIT $2",
            vec![Parameter::Time(now),Parameter::Integer(crate::runs::constants::MONITOR_BATCH_SIZE as i64)]).await?;
        for claim in claims {
            let nodes;
            (tx, nodes) = query_records::<StrandedNode>(tx,
                "SELECT r.location_id,r.target,l.run_id,l.node_key,l.attempt,l.session_id,l.lease_id \
                 FROM {prefix}node_resource_leases l JOIN {prefix}runs r USING(run_id) \
                 WHERE l.run_id=$1 AND l.session_id=r.sandbox_worker_session_id",
                vec![Parameter::Id(claim.request.run_id)]).await?;
            let mut lost: std::collections::BTreeMap<String, crate::runs::models::RunOutcome> =
                Default::default();
            for row in nodes {
                if lost.contains_key(&row.node_key) {
                    continue;
                }
                let node = NodeAttempt {
                    run_id: row.run_id,
                    claim_id: claim.claim_id,
                    session_id: row.session_id,
                    node_key: &row.node_key,
                    attempt: row.attempt,
                };
                tx = LeaseUpdate::Fenced
                    .apply((tx, leader), &node, row.lease_id)
                    .await?;
                lost.insert(row.node_key, crate::runs::models::RunOutcome::Failed);
            }
            tx = claim
                .progress_in(
                    (tx, leader),
                    Some(crate::runs::models::RunOutcome::Failed),
                    "Sandbox worker session expired. Run output incomplete: output stays on the remote worker",
                    &lost,
                )
                .await?;
        }
        let tx = dagnet_control::inventory::main::retire_session::retire_session(tx, None).await?;
        commit(tx).await
    }
}

impl SchedulerState {
    pub async fn recover_capacity(
        &mut self,
        store: &ControlStore,
        host: Uuid,
        sandbox_workers: &[LocalSandboxWorker],
    ) -> Result<(), ControlError> {
        let tx = begin(store, TransactionMode::Read).await?;
        let now = tx.now;
        let (tx, nodes) = query_records::<StrandedNode>(tx,
            "SELECT r.location_id,r.target,l.run_id,l.node_key,l.attempt,l.session_id,l.lease_id \
             FROM {prefix}sandbox_worker_sessions s JOIN {prefix}node_resource_leases l USING(session_id) \
             JOIN {prefix}runs r USING(run_id) WHERE s.host_id=$1 AND s.principal_id IS NULL AND s.expires_at<=$2",
            vec![Parameter::Id(host),Parameter::Time(now)]).await?;
        commit(tx).await?;
        if nodes.is_empty() {
            return Ok(());
        }
        let mut owners: std::collections::BTreeMap<
            Uuid,
            dagnet_process::ownership::models::RecoveredOwnership,
        > = std::collections::BTreeMap::new();
        for node in &nodes {
            if owners.contains_key(&node.run_id) {
                continue;
            }
            let sandbox_worker = sandbox_workers
                .iter()
                .find(|l| l.location_id == node.location_id && l.target == node.target)
                .ok_or_else(|| {
                    ControlError::Invalid(format!(
                        "Restore the local sandbox worker for run {} before reclaiming capacity",
                        node.run_id
                    ))
                })?;
            let claim =
                sandbox_worker.claim(claim_id(node.run_id), AssetRunProcess::RUN_PROCESS_NAMES);
            #[cfg(unix)]
            if !claim
                .project_dir
                .join(claim.names.lock_directory)
                .join(format!("{}.lock", claim.claim_id))
                .is_file()
            {
                return Err(ControlError::Invalid(format!(
                    "Cannot verify the run process lock for run {}",
                    node.run_id
                )));
            }
            let owner = recover_run_process(&claim)?;
            if !run_process_exited(&owner)? {
                return Err(ControlError::Invalid(format!(
                    "Run process for run {} is still running. Stop it before restarting this host.",
                    node.run_id
                )));
            }
            owners.insert(node.run_id, owner);
        }
        let leader = acquire_lease(store, (self.holder, self.origin.as_deref()))
            .await?
            .ok_or_else(|| {
                ControlError::Invalid(
                    "Wait for the previous scheduler lease to expire before recovering capacity"
                        .into(),
                )
            })?;
        let mut tx = begin(store, TransactionMode::Write).await?;
        for row in nodes {
            let node = NodeAttempt {
                run_id: row.run_id,
                claim_id: claim_id(row.run_id),
                session_id: row.session_id,
                node_key: &row.node_key,
                attempt: row.attempt,
            };
            tx = LeaseUpdate::Fenced
                .apply((tx, &leader), &node, row.lease_id)
                .await?;
        }
        commit(tx).await?;
        self.lease = Some(leader);
        Ok(())
    }
}
