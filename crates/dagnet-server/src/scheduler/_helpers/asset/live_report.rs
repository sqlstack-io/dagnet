//! While a worker runs, its report says each node's start and finish, one JSON line each, before the final outcomes. Its contents are untrusted: a line that breaks the rules stops the reading and fails the run.
use crate::runs::models::RunOutcome;
use crate::scheduler::_helpers::asset::events::append;
use crate::scheduler::models::{AssetClaim, AssetWorker};
use dagnet_control::scheduler::{main::check_lease::check_lease, models::SchedulerLease};
use dagnet_store::store::{
    errors::ControlError,
    main::{begin::begin, commit::commit, query::query},
    models::{ControlStore, LeaseStep, Parameter, TransactionMode},
};
use serde_json::json;
use std::collections::BTreeMap;
use std::io::{Read, Seek, SeekFrom};
use uuid::Uuid;

/// The most bytes one poll reads of a report.
const READ_PER_POLL: u64 = 256 * 1024;

/// A node's start, or its finish with how it ended, as the report told it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Told {
    Started(String),
    Finished(String, RunOutcome),
}

/// The longest line the report may hold for `selection`: its longest key, escaped, and the rest of a finish line.
pub(super) fn longest_line(selection: &std::collections::BTreeSet<String>) -> usize {
    selection.iter().map(String::len).max().unwrap_or(0) * 6 + 64
}

/// What one whole line says, or why it breaks the rules: only a start or a finish of a selected node, each once, a start before its finish.
pub(super) fn told_line(
    line: &[u8],
    selection: &std::collections::BTreeSet<String>,
    (started, finished): (
        &std::collections::BTreeSet<String>,
        &BTreeMap<String, RunOutcome>,
    ),
) -> Result<Told, &'static str> {
    if line.len() > longest_line(selection) {
        return Err("Worker report line too long");
    }
    let value: serde_json::Map<String, serde_json::Value> =
        serde_json::from_slice(line).map_err(|_| "Invalid worker report line")?;
    let key = |field: &str| {
        value
            .get(field)
            .and_then(serde_json::Value::as_str)
            .filter(|key| selection.contains(*key))
            .map(str::to_owned)
            .ok_or("Worker report names a node outside the selection")
    };
    let told = match (value.len(), value.contains_key("started")) {
        (1, true) => Told::Started(key("started")?),
        (2, false) => {
            let status: RunOutcome = value
                .get("status")
                .cloned()
                .and_then(|status| serde_json::from_value(status).ok())
                .filter(|status| {
                    matches!(
                        status,
                        RunOutcome::Success
                            | RunOutcome::Warn
                            | RunOutcome::Failed
                            | RunOutcome::Skipped
                    )
                })
                .ok_or("Invalid worker report status")?;
            Told::Finished(key("finished")?, status)
        }
        _ => return Err("Invalid worker report line"),
    };
    match &told {
        Told::Started(key) if started.contains(key) || finished.contains_key(key) => {
            Err("Worker report starts a node twice")
        }
        Told::Finished(key, _) if finished.contains_key(key) => {
            Err("Worker report finishes a node twice")
        }
        _ => Ok(told),
    }
}

impl AssetWorker {
    /// The report's whole lines past what was read, and where they end; a broken line ends the reading for good.
    fn unread(&mut self) -> (Vec<Told>, u64) {
        let (Some(report), None) = (self.report.as_mut(), self.told.broken) else {
            return (Vec::new(), self.told.read);
        };
        let mut bytes = Vec::new();
        if report.seek(SeekFrom::Start(self.told.read)).is_err()
            || report.take(READ_PER_POLL).read_to_end(&mut bytes).is_err()
        {
            return (Vec::new(), self.told.read);
        }
        let selection = &self.claim.request.selection;
        let (mut started, mut finished) = (self.told.started.clone(), self.told.finished.clone());
        let (mut told, mut end) = (Vec::new(), self.told.read);
        // The outcomes come last, with no line end, so only whole lines are told.
        let whole = bytes
            .iter()
            .rposition(|b| *b == b'\n')
            .map_or(0, |at| at + 1);
        for line in bytes[..whole].split_inclusive(|b| *b == b'\n') {
            match told_line(&line[..line.len() - 1], selection, (&started, &finished)) {
                Ok(line_told) => {
                    match &line_told {
                        Told::Started(key) => {
                            started.insert(key.clone());
                        }
                        Told::Finished(key, status) => {
                            finished.insert(key.clone(), *status);
                        }
                    }
                    told.push(line_told);
                    end += line.len() as u64;
                }
                Err(reason) => {
                    self.told.broken = Some(reason);
                    break;
                }
            }
        }
        (told, end)
    }

    /// Projects the starts and finishes the report told since the last poll; what fails to commit is read again next time.
    pub(super) async fn project_told(
        &mut self,
        session: (&ControlStore, &SchedulerLease),
    ) -> Result<(), ControlError> {
        let (told, end) = self.unread();
        if told.is_empty() {
            return Ok(());
        }
        self.claim.project_told(session, &told).await?;
        for line in told {
            match line {
                Told::Started(key) => {
                    self.told.started.insert(key);
                }
                Told::Finished(key, status) => {
                    self.told.finished.insert(key, status);
                }
            }
        }
        self.told.read = end;
        Ok(())
    }
}

impl AssetClaim {
    async fn project_told(
        &self,
        (store, lease): (&ControlStore, &SchedulerLease),
        told: &[Told],
    ) -> Result<(), ControlError> {
        let run = self.request.run_id;
        let mut tx = check_lease(
            begin(store, TransactionMode::Write).await?,
            lease,
            LeaseStep {
                name: "recording a worker's node progress",
                run_id: Some(run),
            },
        )
        .await?;
        for line in told {
            match line {
                Told::Started(key) => {
                    let check = key.starts_with("check:");
                    let kind = if check {
                        "check_started"
                    } else {
                        "node_started"
                    };
                    let id = Uuid::new_v5(&self.claim_id, format!("started:{key}").as_bytes());
                    let change = json!({"change":{"run_id":run,"event_id":id,"claim_id":self.claim_id,"change":{"kind":kind,"node_key":key}}});
                    let ids;
                    (tx, ids) = append(tx, vec![((run, id), kind, change)]).await?;
                    if check {
                        (tx, _) = query(
                            tx,
                            "INSERT INTO {prefix}run_nodes (run_id, node_key, status, writes) VALUES ($1, $2, 'pending', FALSE) ON CONFLICT DO NOTHING",
                            vec![Parameter::Id(run), Parameter::Text(key.clone())],
                        )
                        .await?;
                    }
                    let now = tx.now;
                    (tx, _) = query(
                        tx,
                        "UPDATE {prefix}run_nodes SET status='running',kind=$3,started_at=$4,changed_storage_id=$5 WHERE run_id=$1 AND node_key=$2 AND status='pending'",
                        vec![
                            Parameter::Id(run),
                            Parameter::Text(key.clone()),
                            Parameter::Text(if check { "check" } else { "node" }.into()),
                            Parameter::Time(now),
                            Parameter::Integer(ids[0]),
                        ],
                    )
                    .await?;
                }
                Told::Finished(key, status) => {
                    tx = self
                        .project_outcomes(tx, &BTreeMap::from([(key.clone(), *status)]))
                        .await?;
                }
            }
        }
        commit(tx).await
    }
}

#[cfg(feature = "test-support")]
impl AssetWorker {
    /// A worker of `claim` whose report is `report`, as if its child wrote to it, with no child to supervise.
    #[must_use]
    pub fn with_report(claim: AssetClaim, report: std::fs::File) -> Self {
        let mut worker = <Self as crate::launchers::types::SupervisedWorker>::pending(claim);
        worker.report = Some(report);
        worker
    }
}
