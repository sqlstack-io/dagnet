use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::num::{NonZeroU32, NonZeroUsize};
use std::path::PathBuf;
use std::time::Instant;
use tokio::process::Child;
use uuid::Uuid;
/// Container limits a job asks for; each unset limit falls back to the sandbox worker's.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RunResources {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub memory: Option<MemorySize>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cpus: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pids: Option<u64>,
}

impl RunResources {
    pub fn validate(&self) -> Result<(), &'static str> {
        if self
            .cpus
            .is_some_and(|n| !n.is_normal() || n.is_sign_negative())
        {
            return Err("cpus must be a positive number");
        }
        if self.pids == Some(0) {
            return Err("pids must be a positive whole number");
        }
        Ok(())
    }
}

/// Bytes, written as an integer or with a `k`, `m` or `g` suffix (powers of 1024), as Docker's `--memory` reads it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(transparent)]
pub struct MemorySize(pub u64);

impl MemorySize {
    /// `"512m"`, `"2g"` or `"1073741824"`; the size must be at least one byte.
    pub fn parse(text: &str) -> Result<Self, String> {
        let text = text.trim().to_ascii_lowercase();
        let (digits, scale) = match text.strip_suffix('b').unwrap_or(&text) {
            value if value.ends_with('k') => (&value[..value.len() - 1], 1u64 << 10),
            value if value.ends_with('m') => (&value[..value.len() - 1], 1u64 << 20),
            value if value.ends_with('g') => (&value[..value.len() - 1], 1u64 << 30),
            value => (value, 1),
        };
        match digits.parse::<u64>().map(|count| count.checked_mul(scale)) {
            Ok(Some(bytes)) if bytes > 0 => Ok(Self(bytes)),
            _ => Err(format!(
                "memory must be a positive size such as \"512m\" or \"2g\", not {text:?}"
            )),
        }
    }
}

impl<'de> Deserialize<'de> for MemorySize {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        #[derive(Deserialize)]
        #[serde(untagged)]
        enum Written {
            Bytes(u64),
            Text(String),
        }
        match Written::deserialize(deserializer)? {
            Written::Bytes(0) => Err(serde::de::Error::custom("memory must be at least one byte")),
            Written::Bytes(bytes) => Ok(Self(bytes)),
            Written::Text(text) => Self::parse(&text).map_err(serde::de::Error::custom),
        }
    }
}

/// Physical ownership and stop evidence are independent of the scheduler's durable run state.
#[derive(Debug)]
pub enum RunProcessChild {
    Local(Child),
    RecoveredLocal(dagnet_process::ownership::models::RecoveredOwnership),
    Docker(DockerRunProcess),
}

/// A local run process command with the claim ownership it must hold before running any code.
#[derive(Debug)]
pub struct LocalSpawn {
    pub(super) command: tokio::process::Command,
    pub(super) ownership: dagnet_process::ownership::models::PendingOwnership,
}

/// The `[sandbox_workers]` section of `server.toml`.
#[derive(Debug, Default, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SandboxWorkers {
    #[serde(default)]
    pub local: Vec<LocalSandboxWorker>,
    #[serde(default)]
    pub docker: Vec<DockerSandboxWorker>,
}

#[derive(Clone, Copy, Debug)]
pub struct SandboxWorkerScope<'a> {
    pub location_id: Uuid,
    pub target: &'a str,
    pub server_url: &'a str,
    pub slots: NonZeroUsize,
    pub job_concurrency_caps: &'a BTreeMap<String, NonZeroU32>,
}

/// No executable, project path or API address is supplied by an untrusted run request.
#[derive(Debug, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LocalSandboxWorker {
    /// The location's name; start-up resolves it to `location_id`.
    pub location: String,
    #[serde(skip)]
    pub location_id: Uuid,
    pub target: String,
    pub server_url: String,
    pub slots: NonZeroUsize,
    pub project_dir: PathBuf,
    pub executable: PathBuf,
    /// Lowers a project's job concurrency limits for this location and target; never raises them.
    #[serde(default)]
    pub job_concurrency_caps: BTreeMap<String, NonZeroU32>,
    /// What the development server hands each run process about the files it writes inside the project.
    #[serde(skip)]
    pub written: Vec<(&'static str, PathBuf)>,
}

/// The installation chooses the daemon and location container; the snapshot pins the run process image.
#[derive(Debug, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DockerSandboxWorker {
    /// The location's name; start-up resolves it to `location_id`.
    pub location: String,
    #[serde(skip)]
    pub location_id: Uuid,
    pub target: String,
    pub server_url: String,
    pub slots: NonZeroUsize,
    pub socket: PathBuf,
    pub location_container: String,
    pub executable: String,
    #[serde(default)]
    pub run: RunDefaults,
    /// Lowers a project's job concurrency limits for this location and target; never raises them.
    #[serde(default)]
    pub job_concurrency_caps: BTreeMap<String, NonZeroU32>,
    #[serde(default)]
    pub launch_retry: LaunchRetry,
    #[serde(
        default = "DockerSandboxWorker::failed_retention",
        rename = "failed_container_retention",
        deserialize_with = "DockerSandboxWorker::parse_retention"
    )]
    pub failed_container_retention_seconds: u64,
    #[serde(skip)]
    pub(super) failed_claim: std::sync::Arc<std::sync::Mutex<Option<Uuid>>>,
    #[serde(skip)]
    pub(super) cleanup: Option<(Instant, tokio::task::JoinHandle<()>)>,
    #[serde(skip)]
    pub(super) backlog: std::sync::Arc<std::sync::atomic::AtomicBool>,
}

impl DockerSandboxWorker {
    fn failed_retention() -> u64 {
        3600
    }

    fn parse_retention<'de, D: serde::Deserializer<'de>>(input: D) -> Result<u64, D::Error> {
        let text = String::deserialize(input)?;
        match text.trim() {
            "0s" => Ok(0),
            value => dagnet_cursor::algebra::main::parse_duration::parse_duration(value)
                .and_then(|digits| digits.fixed_seconds())
                .map(|seconds| seconds.unsigned_abs())
                .ok_or_else(|| {
                    serde::de::Error::custom(
                        "failed_container_retention must be a fixed duration such as 1h or 0s",
                    )
                }),
        }
    }
}

/// The host verifies the retained claim and reports the age of a failed ending in seconds.
#[derive(Debug, PartialEq)]
pub enum Removal {
    Keep,
    Remove,
    RemoveAfter(u64),
}

/// How a run launches again while the container API doesn't answer, with `RetryPolicy`'s fields: `max_attempts` counts the first launch, and a launch that would start after `max_elapsed_seconds` from the first failure fails the run instead.
#[derive(Debug, serde::Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct LaunchRetry {
    pub max_attempts: u32,
    pub initial_delay_seconds: f64,
    pub backoff_multiplier: f64,
    pub max_delay_seconds: f64,
    pub max_elapsed_seconds: f64,
    pub jitter: bool,
}

impl Default for LaunchRetry {
    fn default() -> Self {
        Self {
            max_attempts: 5,
            initial_delay_seconds: 5.0,
            backoff_multiplier: 2.0,
            max_delay_seconds: 60.0,
            max_elapsed_seconds: 180.0,
            jitter: true,
        }
    }
}

/// Why a Docker run process didn't start: the container API didn't answer and may on a later attempt, or anything else.
#[derive(Debug)]
pub enum LaunchFailure {
    Unavailable(String),
    Failed(dagnet_store::store::errors::ControlError),
}

/// A claimed run whose launch waits for the container API or starts again after an interrupted one: which of the run's launches it is, its failed attempts so far, when the first failed, when the next starts, the run's credential and the last API error.
#[derive(Debug)]
pub struct Relaunch {
    pub launch: u32,
    pub failed_attempts: u32,
    pub(super) first_failed: Instant,
    pub next_at: Instant,
    pub bearer: String,
    pub reason: String,
}

/// Run process container limits for every run of a sandbox worker; a job's `resources` override them up to `max_memory`.
#[derive(Debug, Default, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RunDefaults {
    pub memory: Option<MemorySize>,
    pub cpus: Option<f64>,
    pub pids: Option<u64>,
    pub cgroup_parent: Option<String>,
    pub max_memory: Option<MemorySize>,
}

#[derive(Clone, Copy, Debug)]
pub enum SandboxWorker<'a> {
    Local(&'a LocalSandboxWorker),
    Docker(&'a DockerSandboxWorker),
}

/// Retain the deterministic identity before create/start, including uncertain HTTP responses.
#[derive(Debug)]
pub struct DockerRunProcess {
    pub(super) claim_label: &'static str,
    pub(super) failed_claim: std::sync::Arc<std::sync::Mutex<Option<Uuid>>>,
    pub(super) run_labels: Option<(Uuid, Uuid)>,
    pub(super) client: reqwest::Client,
    pub name: String,
    pub claim_id: Uuid,
    pub(super) image_id: String,
}

/// Physical run process state borrowed from the host during polling and shutdown.
#[derive(Debug)]
pub struct StoppingRunProcess<'a> {
    pub run_id: Uuid,
    pub child: &'a mut Option<RunProcessChild>,
    pub stopping: &'a mut Option<(Instant, &'static str)>,
    pub exited: bool,
    pub forced: &'a mut bool,
    pub killed: &'a mut bool,
    pub relaunched_at: Option<Instant>,
    pub relaunch: Option<&'a Relaunch>,
}

/// Physical ownership survives leadership loss; only the current fence changes durable lifecycle.
#[derive(Debug)]
pub struct RunProcesses<C> {
    pub(super) configuration: SandboxWorkers,
    pub(super) active: Vec<C>,
    pub(super) output: Option<crate::sandbox_workers::types::RunProcessOutput<C>>,
    pub(super) control_variable: String,
    pub(super) recovered_epoch: Option<i64>,
    /// Days a local location keeps an older snapshot's file copy, and when this owner last pruned them.
    pub(super) snapshot_files: (u16, Option<std::time::Instant>),
    /// Hours a local location's run process environment stays after a run last started from it.
    pub(super) unused_environment_hours: u16,
    /// `[server] max_cancel_grace`: the latest a stopping run process is killed, whatever grace its steps report.
    pub(super) max_cancel_grace: std::time::Duration,
}

/// Only an unavailable container API stops dispatch to this location for the cycle.
#[derive(Debug)]
pub enum LaunchResult {
    Started,
    Rejected,
    Unavailable { ended: bool },
}
