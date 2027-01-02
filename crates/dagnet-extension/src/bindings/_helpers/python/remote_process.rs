//! Keep credentials in the supervisor. Only the pinned inputs and local bindings reach the child.
use crate::bindings::models::LocalDevices;
use dagnet_process::ownership::models::Claim;
use dagnet_server::sandbox_workers::{
    main::terminate_child::terminate_child, models::LocalSpawn, types::SupervisedRunProcess,
};
use dagnet_server::scheduler::{
    models::{AssetClaim, AssetRunProcess},
    types::{DeviceBinder, DeviceCleanup},
};
use dagnet_store::store::errors::ControlError;
use pyo3::{Py, PyAny, Python};
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, BTreeSet},
    io::{Read, Seek, SeekFrom},
    path::PathBuf,
    sync::Arc,
};
use tokio::io::AsyncWriteExt;
use tokio::time::Instant;
use uuid::Uuid;

pub(super) struct Processes {
    executable: PathBuf,
    snapshots: PathBuf,
    binder: Arc<LocalDevices>,
    active: BTreeMap<Uuid, Process>,
}

struct Process {
    child: tokio::process::Child,
    #[cfg(windows)]
    job: dagnet_process::ownership::models::NodeJob,
    claim: Uuid,
    token: String,
    report: std::fs::File,
    offset: u64,
    cleanup: BTreeMap<String, Box<dyn DeviceCleanup>>,
    binding_failed: BTreeSet<String>,
    cleanup_failed: BTreeSet<String>,
}

impl Drop for Process {
    fn drop(&mut self) {
        #[cfg(windows)]
        let _ = self.job.stop();
        let _ = terminate_child(&mut self.child, true);
        let _ = self.child.start_kill();
        for cleanup in std::mem::take(&mut self.cleanup).into_values() {
            tokio::task::spawn_blocking(move || cleanup.cleanup());
        }
    }
}

impl Processes {
    pub(super) fn new(executable: PathBuf, probes: &Py<PyAny>, snapshots: PathBuf) -> Self {
        Self {
            executable,
            snapshots,
            binder: Arc::new(LocalDevices(Python::attach(|py| probes.clone_ref(py)))),
            active: Default::default(),
        }
    }

    pub(super) fn is_idle(&self) -> bool {
        self.active.is_empty()
    }

    pub(super) async fn reports(&mut self) -> Result<Value, ControlError> {
        let mut reports = json!({});
        for (run, process) in &mut self.active {
            reports[run.to_string()] = process.report().await?;
        }
        Ok(reports)
    }

    pub(super) async fn apply(
        &mut self,
        reply: Value,
        deadline: Instant,
    ) -> Result<(), ControlError> {
        for (run, process) in &mut self.active {
            let answer = &reply["runs"][run.to_string()];
            if answer.is_null() {
                return Err(ControlError::Invalid(
                    "Sandbox worker lost its claim".into(),
                ));
            }
            if answer["stop"] == true {
                #[cfg(windows)]
                process.job.stop()?;
                terminate_child(&mut process.child, true)?;
                process.child.start_kill()?;
            } else if let Some(lines) = answer["replies"].as_array() {
                for line in lines {
                    process
                        .reply(self.binder.clone(), line.clone(), deadline)
                        .await?;
                }
            }
        }
        self.active
            .retain(|run, _| reply["runs"][run.to_string()]["ended"] != true);
        if !reply["run_id"].is_null() {
            self.launch(&reply)?;
        }
        Ok(())
    }

    fn launch(&mut self, reply: &Value) -> Result<(), ControlError> {
        let payload = &reply["payload"];
        let run = &payload["run"];
        let invalid = || ControlError::Invalid("Invalid sandbox worker assignment".into());
        let id =
            |value: &Value| serde_json::from_value::<Uuid>(value.clone()).map_err(|_| invalid());
        let run_id = id(&reply["run_id"])?;
        if self.active.contains_key(&run_id)
            || reply["run_id"] != run["run_id"]
            || reply["snapshot_id"] != run["snapshot_id"]
        {
            return Err(invalid());
        }
        let directory = std::env::current_dir()?;
        let claim = Claim {
            project_dir: &directory,
            location_id: id(&run["location_id"])?,
            claim_id: id(&reply["claim_id"])?,
            names: AssetRunProcess::RUN_PROCESS_NAMES,
        };
        let mut command = AssetClaim::build_command(
            (&self.executable, &directory),
            (
                run["target"].as_str().ok_or_else(invalid)?,
                run["job_key"].as_str().ok_or_else(invalid)?,
            ),
            payload,
        );
        command.env("DAGNET_WORKER_SNAPSHOTS", &self.snapshots);
        let token = reply["run_token"].as_str().ok_or_else(invalid)?.to_owned();
        let report = tempfile::Builder::new()
            .append(true)
            .tempfile()?
            .into_file();
        #[cfg(target_os = "linux")]
        let command = {
            let mut command = command;
            dagnet_process::ownership::main::stop_with_parent::stop_with_parent(&mut command);
            command
        };
        let prepared =
            LocalSpawn::prepare(command, &claim)?.with_output(report.try_clone()?, false, true);
        #[cfg(windows)]
        let (child, job) = prepared.spawn_supervised()?;
        #[cfg(unix)]
        let child = prepared.spawn()?;
        self.active.insert(
            run_id,
            Process {
                child,
                #[cfg(windows)]
                job,
                claim: claim.claim_id,
                token,
                report,
                offset: 0,
                cleanup: Default::default(),
                binding_failed: Default::default(),
                cleanup_failed: Default::default(),
            },
        );
        Ok(())
    }
}

impl Process {
    async fn report(&mut self) -> Result<Value, ControlError> {
        let exit = self
            .child
            .try_wait()?
            .map(|status| status.code().unwrap_or(1));
        self.report.seek(SeekFrom::Start(self.offset))?;
        let mut data: Vec<u8> = Vec::new();
        (&mut self.report).take(256 * 1024).read_to_end(&mut data)?;
        let ended =
            exit.is_some() && self.report.metadata()?.len() == self.offset + data.len() as u64;
        if !ended {
            let whole = data
                .iter()
                .rposition(|ch| *ch == b'\n')
                .map_or(0, |i| i + 1);
            if whole == 0 && data.len() == 256 * 1024 {
                return Err(ControlError::Invalid(
                    "Worker report line exceeds the poll limit".into(),
                ));
            }
            data.truncate(whole);
        }
        self.offset += data.len() as u64;
        let data = String::from_utf8(data)
            .map_err(|_| ControlError::Invalid("Invalid worker report".into()))?;
        for line in data.lines() {
            let Ok(item) = serde_json::from_str::<Value>(line) else {
                continue;
            };
            for field in ["release", "release_skip", "finished"] {
                if let Some(key) = item[field].as_str() {
                    self.clean(key).await?;
                }
            }
        }
        if ended {
            for key in self.cleanup.keys().cloned().collect::<Vec<_>>() {
                self.clean(&key).await?;
            }
        }
        Ok(
            json!({"claim_id":self.claim,"run_token":self.token,"data":data,"exit":if ended {exit} else {None},"cleanup_failed":self.cleanup_failed,"binding_failed":self.binding_failed}),
        )
    }

    async fn clean(&mut self, key: &str) -> Result<(), ControlError> {
        if let Some(cleanup) = self.cleanup.remove(key)
            && tokio::task::spawn_blocking(move || cleanup.cleanup())
                .await?
                .is_err()
        {
            self.cleanup_failed.insert(key.into());
        }
        Ok(())
    }

    async fn reply(
        &mut self,
        binder: Arc<LocalDevices>,
        mut line: Value,
        deadline: Instant,
    ) -> Result<(), ControlError> {
        if let Some(devices) = line
            .as_object_mut()
            .and_then(|value| value.remove("devices"))
        {
            let key = line["node_key"].as_str().unwrap_or_default().to_owned();
            let env = tokio::task::spawn_blocking(move || {
                let binding = binder.bind(devices.as_array().cloned().unwrap_or_default())?;
                if Instant::now() >= deadline {
                    let _ = binding.cleanup.cleanup();
                    return Err("Device binding expired".to_owned());
                }
                Ok(binding)
            })
            .await?
            .and_then(|binding| {
                self.cleanup.insert(key.clone(), binding.cleanup);
                binding.env
            });
            if let Ok(env) = env {
                line["env"] = json!(env);
            } else {
                self.binding_failed.insert(key.clone());
                line = json!({"node_key":key,"reason":"Device binding failed"});
            }
        }
        if Instant::now() >= deadline {
            return Err(ControlError::Invalid("Sandbox worker grant expired".into()));
        }
        if let Some(pipe) = self.child.stdin.as_mut() {
            pipe.write_all(format!("{line}\n").as_bytes()).await?;
        }
        Ok(())
    }
}
