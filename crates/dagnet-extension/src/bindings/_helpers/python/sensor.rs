//! A trial reads a published definition, but executes the local project without recording a tick.
use crate::bindings::_helpers::development::command::target;
use crate::bindings::_helpers::python::{commands::LOGIN_HOST, store::HOST};
use dagnet_commands::{
    argv::models::Namespace,
    person_login::main::{
        authorized::authorized, rejection::rejection, target_path::target_path,
        with_person_session::with_person_session,
    },
    sensor::{
        main::run_sensor_invocation::run_sensor_invocation,
        models::{EventSource, SensorHost, SensorTrialArguments, TrialEvent, TrialEvents},
    },
};
use dagnet_server::sensors::models::SensorFunctionOutcome;
use dagnet_store::store::{
    errors::ControlError,
    main::{open_store_with::open_store_with, read_records::read_records},
    models::Parameter,
};
use serde_json::{Value, json};
use std::{path::Path, process::Stdio, time::Duration};
use tokio::io::AsyncWriteExt;
use uuid::Uuid;

pub(super) fn run(args: &Namespace, python: &Path) -> Option<i32> {
    run_sensor_invocation(
        SensorHost {
            login: LOGIN_HOST,
            store: ".dagnet/control.sqlite3",
            effective_target: target,
            trial_events: read,
        },
        (args, Some(python)),
        call,
    )
}

fn read(trial: &SensorTrialArguments) -> Result<(Uuid, TrialEvents<Value>), String> {
    let (location, definition, events) = match &trial.source {
        EventSource::Development { store_url } => tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .map_err(|e| e.to_string())?
            .block_on(local(trial, store_url))
            .map_err(|e| e.to_string())?,
        EventSource::Server {
            origin,
            ca,
            allow_http_login,
            location_id,
        } => {
            let response: Value = with_person_session(
                LOGIN_HOST,
                (origin, ca.as_deref(), *allow_http_login),
                async |client, credential| {
                    let path = target_path(
                        client,
                        (*location_id, &trial.target),
                        &["sensors", &trial.sensor, "events"],
                    )?;
                    let response = authorized(client, reqwest::Method::GET, &path, credential)?
                        .query(&trial.choice.query())
                        .send()
                        .await
                        .map_err(|_| {
                            std::io::Error::other("could not read sensor events from the server")
                        })?;
                    if !response.status().is_success() {
                        return Err(rejection("dgn", response, "Reading sensor events").await);
                    }
                    response
                        .json()
                        .await
                        .map_err(|_| std::io::Error::other("server returned invalid sensor events"))
                },
            )
            .map_err(|e| e.to_string())?;
            let events =
                serde_json::from_value(response["events"].clone()).map_err(|e| e.to_string())?;
            (*location_id, response, events)
        }
    };
    let events = events
        .into_iter()
        .map(|payload: Value| {
            Ok(TrialEvent {
                id: payload["id"].as_str().ok_or("missing event ID")?.to_owned(),
                occurred_at: serde_json::from_value(payload["occurred_at"].clone())
                    .map_err(|e| e.to_string())?,
                summary: format!(
                    "{} {}",
                    payload["kind"].as_str().unwrap_or_default(),
                    payload["status"].as_str().unwrap_or_default()
                ),
                payload,
            })
        })
        .collect::<Result<Vec<_>, String>>()?;
    Ok((
        location,
        TrialEvents {
            sensor: trial.sensor.clone(),
            function: definition["function"]
                .as_str()
                .ok_or("missing sensor function")?
                .into(),
            polling: definition["when"].is_null(),
            run_events: definition["when"]["kind"] == dagnet_server::sensors::constants::RUN_EVENT,
            timeout_seconds: serde_json::from_value(definition["timeout_seconds"].clone())
                .map_err(|e| e.to_string())?,
            events,
        },
    ))
}

async fn local(
    trial: &SensorTrialArguments,
    url: &str,
) -> Result<(Uuid, Value, Vec<Value>), ControlError> {
    let store = open_store_with(url, HOST).await?;
    let rows: Vec<Value> = read_records(
        &store,
        "SELECT location_id FROM {prefix}development_locations WHERE project_path=$1 AND target=$2",
        vec![
            Parameter::Text(trial.project_dir.to_string_lossy().into_owned()),
            Parameter::Text(trial.target.clone()),
        ],
    )
    .await?;
    let row = rows.first().ok_or_else(|| {
        ControlError::Invalid(format!(
            "sensor {} isn't published on target {}; start dgn dev",
            trial.sensor, trial.target
        ))
    })?;
    let location = serde_json::from_value(row["location_id"].clone())
        .map_err(|e| ControlError::Invalid(e.to_string()))?;
    let (transaction, (definition, events)) = dagnet_server::sensors::main::read_trial::read_trial(
        dagnet_store::store::main::begin::begin(
            &store,
            dagnet_store::store::models::TransactionMode::Read,
        )
        .await?,
        (location, &trial.target),
        (&trial.sensor, &trial.choice),
    )
    .await?;
    dagnet_store::store::main::commit::commit(transaction).await?;
    Ok((location, definition, events))
}

async fn call(
    (trial, python): (&SensorTrialArguments, &Path),
    (_, event, seconds): (Uuid, Option<&Value>, u32),
) -> Result<Option<SensorFunctionOutcome>, ControlError> {
    let request = json!({"sensor":trial.sensor,"target":trial.target,"evaluation_id":Uuid::now_v7(),"event":event});
    invoke((python, &trial.project_dir), request, seconds)
        .await
        .map(Some)
}
pub(crate) async fn invoke(
    (python, root): (&Path, &Path),
    request: Value,
    seconds: u32,
) -> Result<SensorFunctionOutcome, ControlError> {
    let mut command = tokio::process::Command::new(python);
    command
        .current_dir(root)
        .args([
            "-I",
            "-B",
            "-c",
            "from dagnet.cli.main._sensor import evaluate_sensor; evaluate_sensor()",
        ])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .kill_on_drop(true);
    for key in [
        "DAGNET_API_KEY",
        "DAGNET_LOCATION_TOKEN",
        "DAGNET_CONTROL_DATABASE_URL",
    ] {
        command.env_remove(key).env_remove(format!("{key}_FILE"));
    }
    let mut child = command.spawn()?;
    let operation = async move {
        child
            .stdin
            .take()
            .ok_or_else(|| ControlError::Invalid("No sensor input".into()))?
            .write_all(request.to_string().as_bytes())
            .await?;
        let output = child.wait_with_output().await?;
        if !output.status.success() {
            return Err(ControlError::Invalid("Sensor interpreter failed".into()));
        }
        serde_json::from_slice(&output.stdout).map_err(|e| ControlError::Invalid(e.to_string()))
    };
    tokio::time::timeout(Duration::from_secs(seconds.into()), operation)
        .await
        .unwrap_or(Ok(SensorFunctionOutcome::TimedOut))
}
