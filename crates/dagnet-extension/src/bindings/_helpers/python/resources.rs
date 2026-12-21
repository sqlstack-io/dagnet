//! The local dispatcher uses the same queue and fencing as network workers.

use dagnet_control::resources::constants::LOCAL_HOST;
use dagnet_control::resources::main::{
    claim_task::claim_task, enqueue_task::enqueue_task, finish_task::finish_task,
    heartbeat::heartbeat, install_resources::install_resources,
};
use dagnet_control::resources::models::{
    ClaimedTask, Enforcement, Heartbeat, QueuedTask, ResourceUnit, TaskOutcome, TaskRequest,
};
use dagnet_store::store::main::open_store_with::open_store_with;
use dagnet_store::store::models::ControlStore;
use dagnet_worker::resources::constants::GPU;
use dagnet_worker::resources::models::{NvidiaGpuProbe, NvidiaLeaseBinder};
use dagnet_worker::resources::types::{LeaseBinder, ResourceProbe};
use pyo3::exceptions::PyValueError;
use pyo3::prelude::{PyErr, PyResult, pyclass, pymethods};
use std::collections::BTreeMap;
use tokio::runtime::{Builder, Runtime};
use uuid::Uuid;

#[pyclass(module = "dagnet._native")]
pub(crate) struct LocalWorker {
    runtime: Runtime,
    store: ControlStore,
    report: Heartbeat,
    claim: Option<ClaimedTask>,
}

#[pymethods]
impl LocalWorker {
    #[cfg(windows)]
    #[staticmethod]
    fn limit_task(memory_bytes: usize) -> PyResult<()> {
        dagnet_process::ownership::main::limit_task::limit_task(memory_bytes)?;
        Ok(())
    }

    #[staticmethod]
    fn inventory(
        units: &str,
        request: &str,
        gpu: bool,
        mps_shares: Option<u32>,
    ) -> PyResult<String> {
        let mut devices: Vec<ResourceUnit> = serde_json::from_str(units).map_err(invalid)?;
        let task: TaskRequest = serde_json::from_str(request).map_err(invalid)?;
        if gpu {
            devices.extend(NvidiaGpuProbe { mps_shares }.probe()?);
        }
        if !task.fits(&devices) {
            return Err(invalid(format!(
                "Cannot place {} on local devices",
                task.node
            )));
        }
        serde_json::to_string(&devices).map_err(invalid)
    }

    #[new]
    fn new(database: &str, units: &str, hard: bool) -> PyResult<Self> {
        let runtime = Builder::new_current_thread().enable_all().build()?;
        let store = runtime
            .block_on(open_store_with(database, LOCAL_HOST))
            .map_err(invalid)?;
        runtime
            .block_on(install_resources(&store))
            .map_err(invalid)?;
        let worker_id = Uuid::now_v7();
        let report = Heartbeat {
            worker_id,
            pool: worker_id.to_string(),
            units: serde_json::from_str(units).map_err(invalid)?,
            enforcement: if hard {
                Enforcement::Hard
            } else {
                Enforcement::Watchdog
            },
        };
        Ok(Self {
            runtime,
            store,
            report,
            claim: None,
        })
    }

    fn renew(&self) -> PyResult<()> {
        self.runtime
            .block_on(heartbeat(&self.store, &self.report))
            .map_err(invalid)
    }

    fn reserve(&mut self, request: &str) -> PyResult<BTreeMap<String, String>> {
        let request: TaskRequest = serde_json::from_str(request).map_err(invalid)?;
        if self.claim.is_some() {
            return Err(invalid("Local worker already holds a lease"));
        }
        self.renew()?;
        let task = QueuedTask {
            task_id: Uuid::now_v7(),
            pool: self.report.pool.clone(),
            placement_timeout_ms: 30_000,
            request,
        };
        self.runtime
            .block_on(enqueue_task(&self.store, &task))
            .map_err(invalid)?;
        let claim = self
            .runtime
            .block_on(claim_task(&self.store, (self.report.worker_id, &task.pool)))
            .map_err(invalid)?
            .ok_or_else(|| invalid("No available local capacity"))?;
        let units = &self.report.units;
        let gpus: Vec<_> = units
            .iter()
            .filter(|unit| unit.kind == GPU)
            .map(|unit| &unit.unit_id)
            .collect();
        let grants: Vec<_> = claim
            .grants
            .iter()
            .filter(|g| gpus.contains(&&g.unit_id))
            .cloned()
            .collect();
        self.claim = Some(claim);
        match (NvidiaLeaseBinder { units }).bind(&grants) {
            Ok(bound) => Ok(bound.env_vars),
            Err(error) => {
                self.finish(false)?;
                Err(error.into())
            }
        }
    }

    fn finish(&mut self, success: bool) -> PyResult<()> {
        let claim = self
            .claim
            .as_ref()
            .ok_or_else(|| invalid("Missing local lease"))?;
        let outcome = if success {
            TaskOutcome::Succeeded
        } else {
            TaskOutcome::Failed
        };
        self.runtime
            .block_on(finish_task(
                &self.store,
                (claim, &self.report.pool, outcome),
            ))
            .map_err(invalid)?;
        self.claim = None;
        Ok(())
    }
}

fn invalid(error: impl std::fmt::Display) -> PyErr {
    PyValueError::new_err(error.to_string())
}
