//! While a run process runs, its report says each preparation step and each node's start and finish, one JSON line each, before the final outcomes. Its contents are untrusted: a line that breaks the rules stops the reading and fails the run.
use crate::runs::models::RunOutcome;
use crate::scheduler::_helpers::asset::events::append;
use crate::scheduler::constants::{
    CLAIM_ITEM, EXPAND_ITEMS, GROUP_INPUTS, ITEM_CANDIDATES, ITEM_INDEX, RECORD_ITEM,
    RECORD_RESULT, RESULT_CANDIDATES, RESULT_LINE_LIMIT, RESULT_MESSAGE_LIMIT, RESULT_PARENTS,
};
use crate::scheduler::models::{AssetClaim, AssetRunProcess, LeaseUpdate, ToldSoFar};
use dagnet_control::inventory::models::NodeAttempt;
use dagnet_control::scheduler::{main::check_lease::check_lease, models::SchedulerLease};
use dagnet_store::store::{
    errors::ControlError,
    main::{begin::begin, commit::commit, query::query},
    models::{ControlStore, ControlTransaction, LeaseStep, Parameter, TransactionMode},
};
use serde_json::json;
use std::collections::BTreeMap;
use std::io::{Read, Seek, SeekFrom};
use uuid::Uuid;

/// The most bytes one poll reads of a report.
const READ_PER_POLL: u64 = 256 * 1024;
/// The preparation steps a run process reports before its first node, in the order it takes them.
pub(super) const STEPS: [&str; 3] = ["fetched", "prepared_environment", "planned"];
/// The longest a reported step may have taken: a day.
const LONGEST_STEP_MS: u64 = 86_400_000;

/// A preparation step's start or end, or a node's start or finish with how it ended, as the report told it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Told {
    Evidence(String, String, serde_json::Value),
    StepStarted(String),
    Step(String, u64),
    Requested(String),
    Release(String, RunOutcome),
    Started(String),
    Finished(String, RunOutcome, Option<(i64, i64)>),
}

impl ToldSoFar {
    pub(super) fn record(&mut self, told: &Told) {
        match told {
            Told::Evidence(key, operation, _) => {
                self.evidence.insert((key.clone(), operation.clone()));
            }
            Told::StepStarted(step) => {
                self.steps_started.insert(step.clone());
            }
            Told::Step(step, _) => {
                self.steps_done.insert(step.clone());
            }
            Told::Requested(key) => {
                self.requested.insert(key.clone());
            }
            Told::Release(key, status) => {
                self.released.insert(key.clone(), *status);
            }
            Told::Started(key) => {
                self.started.insert(key.clone());
            }
            Told::Finished(key, status, _) => {
                self.finished.insert(key.clone(), *status);
            }
        }
    }
}

/// The longest line the report may hold for `selection`: its longest key, escaped, and the rest of a finish line.
pub(super) fn longest_line(selection: &std::collections::BTreeSet<String>) -> usize {
    selection.iter().map(String::len).max().unwrap_or(0) * 6 + 128
}

/// A finished node's status as a line words it: success, warn, failed or skipped.
fn reported_status(status: &serde_json::Value) -> Result<RunOutcome, &'static str> {
    match serde_json::from_value::<RunOutcome>(status.clone()) {
        Ok(
            status @ (RunOutcome::Success
            | RunOutcome::Warn
            | RunOutcome::Failed
            | RunOutcome::Skipped),
        ) => Ok(status),
        Ok(_) | Err(_) => Err("Invalid run process report status"),
    }
}

/// What one whole line says, or why it breaks the rules: a known step's start or end, or a selected node's start or finish, each once.
pub(super) fn told_line(
    line: &[u8],
    selection: &std::collections::BTreeSet<String>,
    seen: &ToldSoFar,
) -> Result<Told, &'static str> {
    if line.len() > RESULT_MESSAGE_LIMIT {
        return Err("Run process report line too long");
    }
    let value: serde_json::Map<String, serde_json::Value> =
        serde_json::from_slice(line).map_err(|_| "Invalid run process report line")?;
    let key = |field: &str| {
        value
            .get(field)
            .and_then(serde_json::Value::as_str)
            .filter(|key| {
                selection.contains(*key)
                    || (matches!(field, "requested" | "started" | "release" | "release_skip")
                        && seen.claimed_items.contains(*key))
            })
            .map(str::to_owned)
            .ok_or("Run process report names a node outside the selection")
    };
    let step = |field: &str| {
        value
            .get(field)
            .and_then(serde_json::Value::as_str)
            .filter(|step| STEPS.contains(step))
            .map(str::to_owned)
            .ok_or("Run process report names an unknown preparation step")
    };
    let only = |fields: &[&str]| {
        value.len() == fields.len() && fields.iter().all(|field| value.contains_key(*field))
    };
    let told = if only(&["evidence", "operation", "body"]) {
        let key = key("evidence")?;
        let operation = value["operation"].as_str().unwrap_or_default();
        if matches!(
            operation,
            CLAIM_ITEM | ITEM_CANDIDATES | RECORD_ITEM | ITEM_INDEX
        ) {
            if !seen.evidence.contains(&(key.clone(), EXPAND_ITEMS.into()))
                || seen.finished.contains_key(&key)
                || seen.evidence.contains(&(key.clone(), RECORD_RESULT.into()))
            {
                return Err("Item request outside runtime expansion");
            }
            return Ok(Told::Evidence(key, operation.into(), value["body"].clone()));
        }
        if (operation != GROUP_INPUTS && !key.starts_with("asset:"))
            || seen.finished.contains_key(&key)
            || seen.evidence.contains(&(key.clone(), operation.to_owned()))
            || !matches!(
                operation,
                GROUP_INPUTS | RESULT_PARENTS | RESULT_CANDIDATES | RECORD_RESULT | EXPAND_ITEMS
            )
            || (operation == EXPAND_ITEMS && !seen.started.contains(&key))
            || (!matches!(operation, RECORD_RESULT | EXPAND_ITEMS) && seen.started.contains(&key))
            || (operation == RECORD_RESULT
                && match value["body"]["outcome"]["status"].as_str() {
                    Some("built") => !seen.started.contains(&key),
                    Some("reused") => {
                        seen.started.contains(&key)
                            || !seen
                                .evidence
                                .contains(&(key.clone(), RESULT_CANDIDATES.into()))
                    }
                    _ => true,
                })
        {
            return Err("Invalid result evidence request");
        }
        Told::Evidence(key, operation.to_owned(), value["body"].clone())
    } else if line.len() > longest_line(selection) && line.len() > longest_line(&seen.claimed_items)
    {
        return Err("Run process report line too long");
    } else if only(&["started"]) {
        Told::Started(key("started")?)
    } else if only(&["requested"]) {
        let key = key("requested")?;
        if !key.starts_with("asset:")
            || seen.requested.contains(&key)
            || seen.started.contains(&key)
            || seen.finished.contains_key(&key)
        {
            return Err("Invalid run process placement request");
        }
        Told::Requested(key)
    } else if only(&["release"]) || only(&["release_skip"]) {
        let (key, outcome) = if only(&["release_skip"]) {
            (key("release_skip")?, RunOutcome::Skipped)
        } else {
            (key("release")?, RunOutcome::Success)
        };
        if !seen.requested.contains(&key)
            || !seen.started.contains(&key)
            || seen.finished.contains_key(&key)
            || seen.released.contains_key(&key)
        {
            return Err("Invalid run process lease release");
        }
        Told::Release(key, outcome)
    } else if only(&["step_started"]) {
        Told::StepStarted(step("step_started")?)
    } else if only(&["step", "ms"]) {
        let ms = value
            .get("ms")
            .and_then(serde_json::Value::as_u64)
            .filter(|ms| *ms <= LONGEST_STEP_MS)
            .ok_or("Invalid run process report step duration")?;
        Told::Step(step("step")?, ms)
    } else if only(&["finished", "status"]) {
        Told::Finished(key("finished")?, reported_status(&value["status"])?, None)
    } else if only(&["finished", "status", "used_bytes", "leased_bytes"]) {
        let key = key("finished")?;
        let used = value["used_bytes"].as_i64().unwrap_or(0);
        let leased = value["leased_bytes"].as_i64().unwrap_or(0);
        if !seen.requested.contains(&key)
            || !seen.started.contains(&key)
            || reported_status(&value["status"])? != RunOutcome::Failed
            || leased <= 0
            || used <= 0
            || (!cfg!(windows) && used < leased)
        {
            return Err("Invalid run process memory report");
        }
        Told::Finished(key, RunOutcome::Failed, Some((used, leased)))
    } else {
        return Err("Invalid run process report line");
    };
    match &told {
        Told::Started(key) if seen.started.contains(key) || seen.finished.contains_key(key) => {
            Err("Run process report starts a node twice")
        }
        Told::Finished(key, _, _) if seen.finished.contains_key(key) => {
            Err("Run process report finishes a node twice")
        }
        Told::StepStarted(step) if seen.steps_started.contains(step) => {
            Err("Run process report starts a step twice")
        }
        Told::Step(step, _) if seen.steps_done.contains(step) => {
            Err("Run process report ends a step twice")
        }
        _ => Ok(told),
    }
}

impl AssetRunProcess {
    /// The report's whole lines past what was read, and where they end; the outcomes come last with no line end, so they are never told here, and a broken line ends the reading for good.
    fn unread(&mut self) -> (Vec<Told>, u64, Vec<u8>) {
        let (Some(report), None) = (self.report.as_mut(), self.told.broken) else {
            return (Vec::new(), self.told.read, Vec::new());
        };
        let mut bytes: Vec<u8> = Vec::new();
        if report.seek(SeekFrom::Start(self.told.read)).is_err()
            || report.take(READ_PER_POLL).read_to_end(&mut bytes).is_err()
        {
            return (Vec::new(), self.told.read, Vec::new());
        }
        let selection = &self.claim.request.selection;
        let mut seen = self.told.seen.clone();
        let (mut told, mut end) = (Vec::new(), self.told.read);
        let whole = bytes
            .iter()
            .rposition(|b| *b == b'\n')
            .map_or(0, |at| at + 1);
        if whole == 0 && bytes.len() > RESULT_LINE_LIMIT && bytes.starts_with(b"{\"evidence\"") {
            self.told.broken = Some("Run process report line too long");
        }
        let mut partial: Vec<u8> = Vec::new();
        if whole > 0 {
            partial.clone_from(&self.told.partial);
        }
        for line in bytes[..whole].split_inclusive(|b| *b == b'\n') {
            let chunk = &line[..line.len() - 1];
            if chunk.len() > RESULT_LINE_LIMIT || partial.len() + chunk.len() > RESULT_MESSAGE_LIMIT
            {
                self.told.broken = Some("Run process report line too long");
                break;
            }
            let message = match chunk {
                [b'+', rest @ ..]
                    if !rest.is_empty()
                        && (!partial.is_empty() || rest.starts_with(b"{\"evidence\"")) =>
                {
                    partial.extend_from_slice(rest);
                    end += line.len() as u64;
                    continue;
                }
                [b'=', rest @ ..] if !partial.is_empty() => {
                    partial.extend_from_slice(rest);
                    partial.as_slice()
                }
                _ if partial.is_empty() => chunk,
                _ => {
                    self.told.broken = Some("Incomplete result evidence");
                    break;
                }
            };
            match told_line(message, selection, &seen) {
                Ok(line_told) => {
                    partial.clear();
                    if let Told::Started(key) = &line_told
                        && seen.claimed_items.contains(key)
                        && !seen.requested.contains(key)
                    {
                        self.told.broken = Some("Item start requires a lease");
                        break;
                    }
                    if let Told::Evidence(key, operation, body) = &line_told
                        && operation == RECORD_ITEM
                    {
                        let item =
                            format!("{key}[{}]", body["item_key"].as_str().unwrap_or_default());
                        if seen.requested.contains(&item)
                            && (self.told.seen.released.get(&item) != Some(&RunOutcome::Success)
                                || self.cleanup_failed.contains(&item)
                                || self.binding_failed.contains(&item))
                        {
                            self.told.broken = Some("Item requires a successful lease release");
                            break;
                        }
                        seen.claimed_items.remove(&item);
                    }
                    if let Told::Evidence(key, operation, _) = &line_told
                        && operation == RECORD_RESULT
                        && seen.requested.contains(key)
                        && (self.told.seen.released.get(key) != Some(&RunOutcome::Success)
                            || self.cleanup_failed.contains(key)
                            || self.binding_failed.contains(key))
                    {
                        self.told.broken = Some("Result requires a successful lease release");
                        break;
                    }
                    if let Told::Finished(key, RunOutcome::Success, _) = &line_told
                        && seen.requested.contains(key)
                        && self.told.seen.released.get(key) != Some(&RunOutcome::Success)
                    {
                        self.told.broken =
                            Some("Run process reported success before lease release");
                        break;
                    }
                    if let Told::Started(key) | Told::Release(key, _) | Told::Finished(key, _, _) =
                        &line_told
                        && seen.requested.contains(key)
                        && !self.held.contains_key(key)
                        && !self.told.seen.released.contains_key(key)
                        && !matches!(&line_told, Told::Finished(_, RunOutcome::Failed, None) if !self.waiting.contains(key) && self.told.seen.requested.contains(key))
                    {
                        self.told.broken = Some("Run process reported a node without a lease");
                        break;
                    }
                    if let Told::Finished(key, _, Some((_, bytes))) = &line_told
                        && self.held.get(key).map(|lease| lease.memory_bytes) != Some(*bytes)
                    {
                        self.told.broken =
                            Some("Run process memory report does not match the lease");
                        break;
                    }
                    seen.record(&line_told);
                    told.push(line_told);
                    end += line.len() as u64;
                }
                Err(reason) => {
                    self.told.broken = Some(reason);
                    break;
                }
            }
        }
        (told, end, partial)
    }

    /// Commit each report batch with its lease updates so a rejected lease rolls back a late result.
    pub(super) async fn project_told(
        &mut self,
        session: (&ControlStore, &SchedulerLease),
    ) -> Result<(), ControlError> {
        let (told, end, partial) = self.unread();
        if self.told.broken.is_some() {
            self.replies = None;
        }
        if told.is_empty() {
            if end > self.told.read {
                self.told.read = end;
                self.told.partial = partial;
            }
            return Ok(());
        }
        for line in &told {
            if let Told::Release(key, _) | Told::Finished(key, _, _) = line {
                self.clean_device(key).await;
            }
        }
        let mut tx = self.claim.project_told(session, &told).await?;
        let mut answers: Vec<serde_json::Value> = Vec::new();
        for line in &told {
            if let Told::Evidence(key, operation, body) = line {
                let answer;
                (tx, answer) = match self
                    .claim
                    .evidence(
                        tx,
                        (key, operation),
                        body,
                        (&self.told, self.placement.as_ref().map(|p| p.0)),
                    )
                    .await
                {
                    Ok(result) => result,
                    Err(ControlError::Invalid(_)) => {
                        self.told.broken = Some("Invalid asset result evidence");
                        self.replies = None;
                        return Ok(());
                    }
                    Err(error) => return Err(error),
                };
                answers.push(answer);
            }
        }
        if let Some((session_id, _)) = &self.placement {
            for line in &told {
                let (key, update) = match line {
                    Told::Started(key) => (key, LeaseUpdate::Renew),
                    Told::Release(key, _) if self.cleanup_failed.contains(key) => {
                        (key, LeaseUpdate::Finished(RunOutcome::Failed))
                    }
                    Told::Release(key, status) | Told::Finished(key, status, _) => {
                        (key, LeaseUpdate::Finished(*status))
                    }
                    _ => continue,
                };
                let Some(held) = self.held.get(key) else {
                    continue;
                };
                let node = NodeAttempt {
                    run_id: self.claim.request.run_id,
                    claim_id: self.claim.claim_id,
                    session_id: *session_id,
                    node_key: key,
                    attempt: held.attempt,
                };
                tx = match update.apply((tx, session.1), &node, held.lease_id).await {
                    Ok(tx) => tx,
                    Err(ControlError::Invalid(_)) => {
                        self.told.broken = Some("Run process reported an inactive node lease");
                        return Ok(());
                    }
                    Err(error) => return Err(error),
                };
            }
        }
        commit(tx).await?;
        let requests = told.iter().filter_map(|line| match line {
            Told::Evidence(key, operation, body) => Some((key, operation, body)),
            _ => None,
        });
        for ((key, operation, body), answer) in requests.zip(answers) {
            if let Some(sender) = &self.replies {
                let reply = json!({"node_key":key,"answer":answer});
                let _ = sender.send(format!("{reply}\n").into_bytes());
            }
            match operation.as_str() {
                CLAIM_ITEM => {
                    self.told.seen.claimed_items.insert(format!(
                        "{key}[{}]",
                        body["item_key"].as_str().unwrap_or_default()
                    ));
                }
                ITEM_CANDIDATES => {
                    self.told.offered.insert(
                        format!("{key}[{}]", body["item_key"].as_str().unwrap_or_default()),
                        answer,
                    );
                }
                RECORD_ITEM => {
                    let item = format!("{key}[{}]", body["item_key"].as_str().unwrap_or_default());
                    self.told.offered.remove(&item);
                    self.told.seen.claimed_items.remove(&item);
                    self.told.seen.requested.remove(&item);
                    self.told.seen.started.remove(&item);
                    self.told.seen.released.remove(&item);
                }
                RESULT_CANDIDATES => {
                    self.told.offered.insert(key.clone(), answer);
                }
                GROUP_INPUTS => self.told.bind_pins(&answer),
                EXPAND_ITEMS => {
                    self.told.mappings.insert(key.clone(), body.clone());
                }
                RECORD_RESULT => {
                    self.told.mappings.remove(key);
                    self.told.offered.remove(key);
                    self.told
                        .pins
                        .insert(key.clone(), answer["source_version"].clone());
                }
                _ => {}
            }
        }
        for line in &told {
            if let Told::Requested(key) = line {
                self.waiting.insert(key.clone());
            }
            if let Told::Release(key, _) = line
                && let Some(sender) = &self.replies
            {
                let reply = if self.cleanup_failed.contains(key) {
                    json!({"node_key":key,"released":false,"reason":"Device cleanup failed"})
                } else {
                    json!({"node_key":key,"released":true})
                };
                let _ = sender.send(format!("{reply}\n").into_bytes());
            }
            if let Told::Finished(key, _, _) | Told::Release(key, _) = line {
                self.held.remove(key);
            }
            self.told.seen.record(line);
        }
        self.told.read = end;
        self.told.partial = partial;
        Ok(())
    }
}

impl AssetClaim {
    async fn project_told(
        &self,
        (store, lease): (&ControlStore, &SchedulerLease),
        told: &[Told],
    ) -> Result<ControlTransaction, ControlError> {
        let run = self.request.run_id;
        let tx = check_lease(
            begin(store, TransactionMode::Write).await?,
            lease,
            LeaseStep {
                name: "recording a run process's node progress",
                run_id: Some(run),
            },
        )
        .await?;
        let mut tx = self.live_claim(tx).await?;
        for line in told {
            match line {
                Told::Requested(_) | Told::Release(_, _) | Told::Evidence(..) => continue,
                Told::StepStarted(step) | Told::Step(step, _) => {
                    let (kind, change) = match line {
                        Told::Step(_, ms) => (
                            "step_finished",
                            json!({"kind":"step_finished","step":step,"duration_ms":ms}),
                        ),
                        _ => ("step_started", json!({"kind":"step_started","step":step})),
                    };
                    let id = Uuid::new_v5(&self.claim_id, format!("{kind}:{step}").as_bytes());
                    let change = json!({"change":{"run_id":run,"event_id":id,"claim_id":self.claim_id,"change":change}});
                    (tx, _) = append(tx, vec![((run, id), kind, change)]).await?;
                }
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
                Told::Finished(key, status, memory) => {
                    tx = self
                        .project_outcomes(tx, &BTreeMap::from([(key.clone(), *status)]), *memory)
                        .await?;
                }
            }
        }
        Ok(tx)
    }
}

/// A new report file for a run process's child to write and the server to read while it does; the child's writes land at the end, wherever the server's reads leave the position they share.
pub(crate) fn report_file() -> std::io::Result<std::fs::File> {
    Ok(tempfile::Builder::new()
        .append(true)
        .tempfile()?
        .into_file())
}

impl AssetRunProcess {
    /// A run process of `claim` with a new report and no child to supervise, and the handle its child would write the report with.
    pub fn with_report(claim: AssetClaim) -> std::io::Result<(Self, std::fs::File)> {
        let report = report_file()?;
        let child = report.try_clone()?;
        let mut run_process =
            <Self as crate::sandbox_workers::types::SupervisedRunProcess>::pending(claim);
        run_process.report = Some(report);
        Ok((run_process, child))
    }
}
