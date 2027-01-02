//! Enroll once, then poll only with the short-lived host credential.
use crate::bindings::_helpers::python::{inventory, store::log};
use crate::bindings::models::{WorkerFile, WorkerSession};
use dagnet_api::api::main::{client_response::client_response, connect_client::connect_client};
use dagnet_api::api::models::ClientRelease;
use dagnet_commands::argv::{main::text::text, models::Namespace};
use dagnet_commands::person_login::main::environment_api_key::environment_api_key;
use dagnet_commands::roles::main::shutdown_signal::shutdown_signal;
use dagnet_control::inventory::constants::SESSION_TTL;
use dagnet_store::store::errors::ControlError;
use pyo3::Python;
use serde_json::{Value, json};
use std::path::PathBuf;
use tokio::time::{Duration, Instant};

pub(super) fn run(args: &Namespace, executable: PathBuf) -> Result<(), ControlError> {
    let path = text(args, "worker_config")
        .ok_or_else(|| ControlError::Invalid("Missing --config".into()))?;
    let config: WorkerFile = toml::from_str(&std::fs::read_to_string(path)?)
        .map_err(|error: toml::de::Error| ControlError::Invalid(error.message().into()))?;
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()?
        .block_on(async {
            tokio::select! {
                result = shutdown_signal() => result,
                result = serve(config, executable) => result,
            }
        })
}

async fn serve(config: WorkerFile, executable: PathBuf) -> Result<(), ControlError> {
    let worker = config.sandbox_worker;
    let release = ClientRelease {
        header: "x-dagnet-version",
        version: Some(env!("CARGO_PKG_VERSION")),
    };
    let key = environment_api_key("DAGNET_API_KEY")?.ok_or_else(|| {
        ControlError::Invalid("Set DAGNET_API_KEY to enroll this sandbox worker".into())
    })?;
    let enrollment =
        connect_client(&worker.server, &key, release).map_err(std::io::Error::other)?;
    drop(key);
    let mut endpoint = enrollment
        .endpoint(&[
            "api",
            "locations",
            &worker.location,
            "targets",
            &worker.target,
            "sandbox-workers",
            "sessions",
        ])
        .map_err(std::io::Error::other)?;
    log("Enrolling sandbox worker...");
    let (host, probes) = inventory::load(config.hardware, worker.host_id).await?;
    let scope = format!("{}\0{}\0{}", worker.server, worker.location, worker.target);
    let snapshots = std::env::current_dir()?
        .join(".dagnet/worker-snapshots")
        .join(uuid::Uuid::new_v5(&host, scope.as_bytes()).to_string());
    super::remote_cache::start(&snapshots)?;
    let (mut probes, mut units) = inventory::read(probes).await?;
    let python = Python::attach(|py| {
        let version = py.version_info();
        format!("{}.{}", version.major, version.minor)
    });
    let enforcement = if cfg!(windows) { "hard" } else { "watchdog" };
    let shutdown_margin = Duration::from_secs(3);
    let budget = SESSION_TTL - shutdown_margin;
    let mut deadline = Instant::now() + budget;
    let session: WorkerSession = client_response(enrollment.client.post(endpoint.clone()).json(&json!({
        "host_id":host, "devices":units, "enforcement":enforcement, "python_version":python, "slots":worker.slots
    }))).await.map_err(std::io::Error::other)?;
    drop(enrollment);
    let connection = connect_client(&worker.server, &session.session_token, release)
        .map_err(std::io::Error::other)?;
    endpoint
        .path_segments_mut()
        .map_err(|()| ControlError::Invalid("Invalid worker endpoint".into()))?
        .extend([&session.session_id.to_string(), "poll"]);
    drop(session);
    log(&format!(
        "Sandbox worker {host} enrolled. Serving {} on {}.",
        worker.location, worker.target
    ));
    let mut refreshed = Instant::now();
    let mut processes =
        super::remote_process::Processes::new(executable, &probes, snapshots.clone());
    super::remote_cache::sweep(snapshots.clone());
    let mut swept = Instant::now();
    loop {
        if processes.is_idle() && swept.elapsed() >= Duration::from_secs(3600) {
            super::remote_cache::sweep(snapshots.clone());
            swept = Instant::now();
        }
        let renewal = async {
            if refreshed.elapsed() >= Duration::from_secs(5) {
                (probes, units) = inventory::read(probes).await?;
                refreshed = Instant::now();
            }
            let reports = processes.reports().await?;
            let poll = connection
                .client
                .post(endpoint.clone())
                .timeout(Duration::from_secs(10))
                .json(&json!({"devices": units, "reports":reports}));
            let sent = Instant::now();
            let reply: Value = client_response(poll).await.map_err(std::io::Error::other)?;
            Ok::<_, ControlError>((sent, reply, probes, units))
        };
        let expired = || ControlError::Invalid("Sandbox worker heartbeat deadline missed".into());
        let (sent, reply, next, readings) = tokio::time::timeout_at(deadline, renewal)
            .await
            .map_err(|_| expired())??;
        if Instant::now() >= deadline {
            return Err(expired());
        }
        (probes, units) = (next, readings);
        deadline = sent + budget;
        tokio::time::timeout_at(deadline, processes.apply(reply, deadline))
            .await
            .map_err(|_| expired())??;
        tokio::time::sleep(Duration::from_millis(if processes.is_idle() {
            1000
        } else {
            150
        }))
        .await;
    }
}
