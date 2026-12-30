//! A child may name a selected node, but only its pinned definition sets the amounts.
use crate::runs::models::RunOutcome;
use crate::scheduler::constants::{CPU, GPU};
use crate::scheduler::models::{AssetRunHost, AssetRunProcess, LeaseUpdate};
use dagnet_control::inventory::models::{Admission, NodeAttempt};
use dagnet_control::scheduler::models::SchedulerLease;
use dagnet_store::store::{
    errors::ControlError,
    main::{begin::begin, commit::commit, query_records::query_records},
    models::{ControlStore, Parameter, TransactionMode},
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

impl AssetRunProcess {
    pub(super) async fn clean_device(&mut self, key: &str) {
        if let Some(binding) = self.cleanup.remove(key)
            && !matches!(
                tokio::task::spawn_blocking(move || binding.cleanup()).await,
                Ok(Ok(()))
            )
        {
            self.cleanup_failed.insert(key.to_owned());
        }
    }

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
            && (self.remote || !self.held.is_empty() || !self.waiting.is_empty())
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
                    self.told.broken = Some("Run process lost its node lease");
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
                    self.told.broken = Some("Invalid run process placement request");
                    self.replies = None;
                    return Ok(());
                }
                Err(error) => return Err(error),
            };
            let (tx, devices) = if matches!(&decision, Admission::Granted(_, leases) if leases.iter().any(|l| l.unit_id != CPU))
            {
                query_records::<serde_json::Value>(tx, "SELECT u.kind,l.unit_id,l.amount_microunits,l.memory_bytes,u.attributes \
                    FROM {prefix}node_resource_leases l JOIN {prefix}sandbox_worker_units u USING(session_id,unit_id) \
                    WHERE l.run_id=$1 AND l.node_key=$2 AND l.session_id=$3 AND u.kind<>'cpu' ORDER BY l.unit_id",
                    vec![Parameter::Id(run.run_id),Parameter::Text(key.clone()),Parameter::Id(*session_id)]).await?
            } else {
                (tx, Vec::new())
            };
            commit(tx).await?;
            let reply = match decision {
                Admission::Waiting(_) => continue,
                Admission::Unplaceable => {
                    json!({"node_key":key,"reason":"unplaceable: no live worker eligible for this run can fit the request"})
                }
                Admission::TimedOut => json!({"node_key":key,"reason":"placement_timeout"}),
                Admission::Granted(_, leases) => {
                    let cpu = leases.iter().find(|lease| lease.unit_id == CPU);
                    self.held
                        .insert(key.clone(), cpu.unwrap_or(&leases[0]).clone());
                    let mut reply = json!({"node_key":key,"cpu":cpu.map_or(0, |l| l.amount_microunits / 1_000_000),"memory":cpu.map_or(0, |l| l.memory_bytes),"gpu":0,"gpu_memory":0,"extra":{},"env":{}});
                    if !devices.is_empty() {
                        let mut amounts = std::collections::BTreeMap::<&str, i64>::new();
                        for device in &devices {
                            let kind = device["kind"].as_str().unwrap_or_default();
                            *amounts.entry(kind).or_default() +=
                                device["amount_microunits"].as_i64().unwrap_or_default();
                            if kind == GPU {
                                reply["gpu_memory"] = device["memory_bytes"].clone();
                            }
                        }
                        for (kind, amount) in amounts {
                            let value = json!(amount as f64 / 1_000_000.0);
                            if kind == GPU {
                                reply["gpu"] = value;
                            } else {
                                reply["extra"][kind] = value;
                            }
                        }
                        if self.remote {
                            reply["devices"] = json!(devices);
                        } else {
                            let binder = scheduler.binder.clone();
                            let binding = tokio::task::spawn_blocking(move || {
                                binder
                                    .ok_or_else(|| "Device binding unavailable".to_owned())?
                                    .bind(devices)
                            })
                            .await?;
                            let env = binding.and_then(|binding| {
                                self.cleanup.insert(key.clone(), binding.cleanup);
                                binding.env
                            });
                            if let Ok(env) = env {
                                reply["env"] = json!(env);
                            } else {
                                self.binding_failed.insert(key.clone());
                                reply = json!({"node_key":key,"reason":"Device binding failed"});
                            }
                        }
                    }
                    reply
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
