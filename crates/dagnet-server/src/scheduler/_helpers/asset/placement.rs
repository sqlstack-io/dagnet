//! A child may name a selected node, but only its pinned definition sets the amounts.
use crate::runs::models::RunOutcome;
use crate::scheduler::models::{AssetRunHost, AssetWorker, LeaseUpdate};
use dagnet_control::inventory::models::{Admission, NodeAttempt};
use dagnet_control::scheduler::models::SchedulerLease;
use dagnet_store::store::{
    errors::ControlError,
    main::{begin::begin, commit::commit},
    models::{ControlStore, TransactionMode},
};
use serde_json::json;
use tokio::io::AsyncWriteExt;
use tokio::sync::mpsc;

/// At most one reply per selected node. Never wait for a pipe while supervising other runs.
pub(super) fn replies(mut pipe: tokio::process::ChildStdin) -> mpsc::UnboundedSender<Vec<u8>> {
    let (send, mut receive) = mpsc::unbounded_channel::<Vec<u8>>();
    tokio::spawn(async move {
        while let Some(line) = receive.recv().await {
            if pipe.write_all(&line).await.is_err() {
                break;
            }
        }
    });
    send
}

impl AssetWorker {
    /// Refresh the run while waiting or holding capacity. Admission and renewal both require a responsive claim.
    pub(super) async fn update_capacity(
        &mut self,
        (store, leader): (&ControlStore, &SchedulerLease),
        end: Option<RunOutcome>,
    ) -> Result<(), ControlError> {
        let Some((session_id, scheduler)) = &self.placement else {
            return Ok(());
        };
        let run = &self.claim.request;
        let attempt = NodeAttempt {
            run_id: run.run_id,
            claim_id: self.claim.claim_id,
            node_key: "",
            attempt: run.member_attempt.unwrap_or(1).into(),
            session_id: *session_id,
        };
        let renew = end.is_none()
            && (!self.held.is_empty() || !self.waiting.is_empty())
            && self.renewed.elapsed() >= dagnet_control::inventory::constants::SESSION_TTL / 3;
        if renew {
            crate::runs::main::execution::refresh_claim::refresh_claim::<AssetRunHost>(
                (store, store),
                (run.run_id, self.claim.claim_id),
                Default::default(),
            )
            .await?;
        }
        for key in self.held.keys().cloned().collect::<Vec<_>>() {
            let update = match end {
                Some(status) => LeaseUpdate::Finished(status),
                None if renew && self.stopping.is_none() => LeaseUpdate::Renew,
                None => continue,
            };
            let tx = begin(store, TransactionMode::Write).await?;
            let id = self.held[&key].lease_id;
            let node = NodeAttempt {
                node_key: &key,
                ..attempt
            };
            match update.apply((tx, leader), &node, id).await {
                Ok(tx) => commit(tx).await?,
                Err(ControlError::Invalid(_)) if end.is_none() => {
                    self.told.broken = Some("Worker lost its node lease");
                    break;
                }
                Err(ControlError::Invalid(_)) => {
                    let tx = begin(store, TransactionMode::Write).await?;
                    commit(LeaseUpdate::Fenced.apply((tx, leader), &node, id).await?).await?;
                }
                Err(error) => return Err(error),
            }
            if end.is_some() {
                self.held.remove(&key);
            }
        }
        if renew {
            self.renewed = std::time::Instant::now();
        }
        if self.told.broken.is_some()
            && !self.held.is_empty()
            && self.exit.is_none()
            && let Some(child) = self.child.as_mut()
        {
            child.kill().await?;
        }
        if self.told.broken.is_some()
            || end.is_some()
            || self.exit.is_some()
            || self.stopping.is_some()
        {
            self.replies = None;
            return Ok(());
        }
        let Some(sender) = &self.replies else {
            return Ok(());
        };
        for key in self.waiting.clone() {
            let tx = begin(store, TransactionMode::Write).await?;
            let node = NodeAttempt {
                node_key: &key,
                ..attempt
            };
            let (tx, decision) = match scheduler.admit_node((tx, leader), &node).await {
                Ok(result) => result,
                Err(ControlError::Invalid(_)) => {
                    self.told.broken = Some("Invalid worker placement request");
                    self.replies = None;
                    return Ok(());
                }
                Err(error) => return Err(error),
            };
            commit(tx).await?;
            let reply = match decision {
                Admission::Waiting(_) => continue,
                Admission::Unplaceable => {
                    json!({"node_key":key,"reason":"unplaceable: no live worker for this target can fit the request"})
                }
                Admission::TimedOut => json!({"node_key":key,"reason":"placement_timeout"}),
                Admission::Granted(_, leases) => {
                    let lease = &leases[0];
                    self.held.insert(key.clone(), lease.clone());
                    json!({"node_key":key,"cpu":lease.amount_microunits / 1_000_000,"memory":lease.memory_bytes})
                }
            };
            self.waiting.remove(&key);
            if sender.send(format!("{reply}\n").into_bytes()).is_err() {
                break;
            }
        }
        Ok(())
    }
}
