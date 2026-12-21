//! The local dispatcher uses the same queue and fencing as network workers.

use dagnet_control::resources::constants::LOCAL_HOST;
use dagnet_control::resources::main::{
    claim_task::claim_task, enqueue_task::enqueue_task, finish_task::finish_task,
    heartbeat::heartbeat, install_resources::install_resources,
};
use dagnet_control::resources::models::{
    ClaimedTask, Enforcement, Grant, Heartbeat, QueuedTask, ResourceUnit, TaskOutcome, TaskRequest,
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
    claims: BTreeMap<String, ClaimedTask>,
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
    fn new(database: &str) -> PyResult<Self> {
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
            environment: None,
            pool: worker_id.to_string(),
            units: Vec::new(),
            enforcement: Enforcement::Hard,
        };
        Ok(Self {
            runtime,
            store,
            report,
            claims: BTreeMap::new(),
        })
    }

    #[pyo3(signature = (units=None))]
    fn renew(&mut self, units: Option<&str>) -> PyResult<()> {
        if let Some(units) = units {
            self.report.units = serde_json::from_str(units).map_err(invalid)?;
        }
        self.runtime
            .block_on(heartbeat(&self.store, &self.report))
            .map_err(invalid)
    }

    fn enqueue(&mut self, request: &str, units: &str, hard: bool) -> PyResult<()> {
        let request: TaskRequest = serde_json::from_str(request).map_err(invalid)?;
        if !hard {
            self.report.enforcement = Enforcement::Watchdog;
        }
        self.renew(Some(units))?;
        let task = QueuedTask {
            task_id: Uuid::now_v7(),
            pool: self.report.pool.clone(),
            placement_timeout_ms: 30_000,
            request,
        };
        self.runtime
            .block_on(enqueue_task(&self.store, &task, &[]))
            .map_err(invalid)
    }

    fn reserve(&mut self, node: &str) -> PyResult<Option<BTreeMap<String, String>>> {
        let Some(claim) = self
            .runtime
            .block_on(claim_task(
                &self.store,
                (self.report.worker_id, &self.report.pool),
            ))
            .map_err(invalid)?
        else {
            return Ok(None);
        };
        if claim.node != node || self.claims.contains_key(node) {
            return Err(invalid("Unexpected local lease"));
        }
        let binding = bind_devices(&self.report.units, &claim.grants);
        self.claims.insert(node.to_owned(), claim);
        match binding {
            Ok(environment) => Ok(Some(environment)),
            Err(error) => {
                self.finish(node, false)?;
                Err(error.into())
            }
        }
    }

    #[staticmethod]
    fn bind_claim(units: &str, request: &str, grants: &str) -> PyResult<BTreeMap<String, String>> {
        let units: Vec<ResourceUnit> = serde_json::from_str(units).map_err(invalid)?;
        let task: TaskRequest = serde_json::from_str(request).map_err(invalid)?;
        let grants: Vec<Grant> = serde_json::from_str(grants).map_err(invalid)?;
        let mut available: BTreeMap<_, _> =
            units.into_iter().map(|u| (u.unit_id.clone(), u)).collect();
        let mut leased: Vec<ResourceUnit> = Vec::new();
        for grant in &grants {
            let Some(mut unit) = available.remove(&grant.unit_id) else {
                return Err(invalid("Unknown or duplicate leased unit"));
            };
            if grant.amount_micros > unit.capacity_micros || grant.memory_bytes > unit.memory_bytes
            {
                return Err(invalid("Lease exceeds worker capacity"));
            }
            unit.capacity_micros = grant.amount_micros;
            unit.memory_bytes = grant.memory_bytes;
            leased.push(unit);
        }
        if !task.matches_grants(&leased, &grants) {
            return Err(invalid("Lease does not cover the task request"));
        }
        Ok(bind_devices(&leased, &grants)?)
    }

    fn grants(&self, node: &str) -> PyResult<String> {
        let claim = self
            .claims
            .get(node)
            .ok_or_else(|| invalid("Missing local lease"))?;
        serde_json::to_string(&claim.grants).map_err(invalid)
    }

    fn finish(&mut self, node: &str, success: bool) -> PyResult<()> {
        let claim = self
            .claims
            .get(node)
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
        self.claims.remove(node);
        Ok(())
    }
}

fn bind_devices(
    units: &[ResourceUnit],
    grants: &[Grant],
) -> std::io::Result<BTreeMap<String, String>> {
    let devices: Vec<_> = units
        .iter()
        .filter(|unit| unit.kind == GPU)
        .map(|unit| &unit.unit_id)
        .collect();
    let gpu: Vec<_> = grants
        .iter()
        .filter(|grant| devices.contains(&&grant.unit_id))
        .cloned()
        .collect();
    Ok((NvidiaLeaseBinder { units }).bind(&gpu)?.env_vars)
}

fn invalid(error: impl std::fmt::Display) -> PyErr {
    PyValueError::new_err(error.to_string())
}
