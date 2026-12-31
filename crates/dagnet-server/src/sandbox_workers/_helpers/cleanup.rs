//! A location has one background sweep. Re-listing retries missed exits and failed deletes.
use crate::sandbox_workers::_helpers::docker::{docker_client, docker_error};
use crate::sandbox_workers::constants::{CONTAINER_BACKLOG, CONTAINER_ID_LENGTH, EXITED};
use crate::sandbox_workers::models::{DockerSandboxWorker, Removal};
use crate::sandbox_workers::types::SupervisedRunProcess;
use dagnet_store::store::errors::ControlError;
use dagnet_store::store::models::ControlStore;
use reqwest::{Client, StatusCode};
use serde_json::{Value, json};
use std::io::Write;
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};
use uuid::Uuid;

impl DockerSandboxWorker {
    pub(super) fn clean_finished<C: SupervisedRunProcess>(
        &mut self,
        store: &ControlStore,
        finished: bool,
    ) {
        let Some(identity) = C::DOCKER_IDENTITY else {
            return;
        };
        if self.cleanup.as_ref().is_some_and(|(at, task)| {
            !task.is_finished() || (!finished && at.elapsed() < Duration::from_secs(30))
        }) {
            return;
        }
        let socket = self.socket.clone();
        let store = store.clone();
        let location = self.location_id;
        let target = self.target.clone();
        let retention = self.failed_container_retention_seconds;
        let backlog = self.backlog.clone();
        let task = tokio::spawn(async move {
            let result = async {
                let client = docker_client(&socket)?;
                let candidates = finished_containers(&client, identity, location).await?;
                if !backlog.swap(candidates.len() >= CONTAINER_BACKLOG, Ordering::Relaxed)
                    && candidates.len() >= CONTAINER_BACKLOG
                {
                    drop(writeln!(
                        std::io::stderr().lock(),
                        "{} finished worker containers at location {location}",
                        candidates.len()
                    ));
                }
                for batch in candidates.chunks(16) {
                    for (id, run, claim) in batch {
                        let decision =
                            C::container_removal(&store, (location, &target), (*run, *claim))
                                .await?;
                        if let Err(error) = remove_finished(&client, id, decision, retention).await
                        {
                            drop(writeln!(
                                std::io::stderr().lock(),
                                "Worker container cleanup for run {run} will retry: {error}"
                            ));
                        }
                    }
                    tokio::time::sleep(Duration::from_millis(50)).await;
                }
                Ok::<_, ControlError>(())
            }
            .await;
            if let Err(error) = result {
                drop(writeln!(
                    std::io::stderr().lock(),
                    "Worker container cleanup at location {location} will retry: {error}"
                ));
            }
        });
        self.cleanup = Some((Instant::now(), task));
    }
}

/// Older workers have only the claim label. A partial or conflicting pair is not legacy.
async fn finished_containers(
    client: &Client,
    (prefix, namespace): (&str, &str),
    location: Uuid,
) -> Result<Vec<(String, Uuid, Uuid)>, ControlError> {
    let claim = format!("{namespace}.claim-id");
    let filters = json!({"status":["exited"], "label":[claim]});
    let rows: Vec<Value> = client
        .get("http://localhost/containers/json?all=true")
        .query(&[("filters", filters.to_string())])
        .send()
        .await
        .and_then(reqwest::Response::error_for_status)
        .map_err(docker_error)?
        .json()
        .await
        .map_err(docker_error)?;
    let name = format!("{prefix}-{location}-");
    let location_key = format!("{namespace}.location-id");
    let run_key = format!("{namespace}.run-id");
    Ok(rows
        .iter()
        .filter_map(|row| {
            let id = row["Id"].as_str()?;
            if row["State"] != EXITED
                || id.len() != CONTAINER_ID_LENGTH
                || !id.as_bytes().iter().all(u8::is_ascii_hexdigit)
            {
                return None;
            }
            let run = row["Names"]
                .as_array()?
                .first()?
                .as_str()?
                .trim_start_matches('/')
                .strip_prefix(&name)?;
            let Ok(run_id) = Uuid::parse_str(run) else {
                return None;
            };
            if run != run_id.to_string() {
                return None;
            }
            let labels = &row["Labels"];
            let Ok(claim_id) = Uuid::parse_str(labels[&claim].as_str()?) else {
                return None;
            };
            if (labels.get(&location_key).is_some() || labels.get(&run_key).is_some())
                && (labels[&location_key] != location.to_string() || labels[&run_key] != run)
            {
                return None;
            }
            Some((id.to_owned(), run_id, claim_id))
        })
        .collect())
}

/// Never force deletion: a concurrent restart must win, and a reused name must never be targeted.
async fn remove_finished(
    client: &Client,
    id: &str,
    decision: Removal,
    retention: u64,
) -> Result<(), ControlError> {
    if decision == Removal::Keep || matches!(decision, Removal::RemoveAfter(age) if age < retention)
    {
        return Ok(());
    }
    let response = client
        .delete(format!("http://localhost/containers/{id}"))
        .send()
        .await
        .map_err(docker_error)?;
    if response.status() != StatusCode::NOT_FOUND {
        response.error_for_status().map_err(docker_error)?;
    }
    Ok(())
}

#[cfg(all(unix, test))]
#[path = "../../../tests/sandbox_workers/test_cleanup.rs"]
mod tests;
