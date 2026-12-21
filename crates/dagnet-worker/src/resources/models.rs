//! Local bindings are applied only to a child command, not to the worker environment.

use std::collections::{BTreeMap, BTreeSet};
use std::io::{self, Error, ErrorKind};
use std::process::Command;

use crate::resources::constants::{FULL_PERCENT, GPU, LIMIT, MIB, NVIDIA_ID, THREADS, VISIBLE};
use crate::resources::main::_parse_device::parse_device;
use crate::resources::types::{LeaseBinder, ResourceProbe};
use dagnet_control::resources::constants::WHOLE;
use dagnet_control::resources::models::{Grant, ResourceUnit};

#[derive(Debug, Default, PartialEq, Eq)]
pub struct BoundEnvironment {
    pub env_vars: BTreeMap<String, String>,
    pub cgroup_memory_bytes: Option<u64>,
    pub cgroup_cpu_quota: Option<u64>,
}

#[derive(Debug)]
pub struct StaticProbe(pub Vec<ResourceUnit>);

impl ResourceProbe for StaticProbe {
    fn probe(&self) -> io::Result<Vec<ResourceUnit>> {
        Ok(self.0.clone())
    }
}

#[derive(Debug)]
pub struct NoopBinder;

impl LeaseBinder for NoopBinder {
    fn bind(&self, _: &[Grant]) -> io::Result<BoundEnvironment> {
        Ok(BoundEnvironment::default())
    }
}

#[derive(Debug)]
pub struct NvidiaGpuProbe {
    /// Set only after verifying the local MPS daemon is accepting clients.
    pub mps_shares: Option<u32>,
}

impl ResourceProbe for NvidiaGpuProbe {
    fn probe(&self) -> io::Result<Vec<ResourceUnit>> {
        let output = Command::new("nvidia-smi")
            .args([
                "--query-gpu=uuid,name,memory.total,memory.free",
                "--format=csv,noheader,nounits",
            ])
            .output()?;
        if !output.status.success() {
            return Err(Error::other("GPU inventory failed"));
        }
        let text = std::str::from_utf8(&output.stdout)
            .map_err(|e| Error::new(ErrorKind::InvalidData, e))?;
        let mut units: Vec<ResourceUnit> = text
            .lines()
            .map(|line| parse_device(self.mps_shares, line))
            .collect::<io::Result<_>>()?;
        if let Some(mask) = std::env::var_os(VISIBLE) {
            let mask = mask
                .to_str()
                .ok_or_else(|| Error::other("Invalid device mask"))?;
            let allowed: BTreeSet<_> = mask.split(',').map(str::trim).collect();
            units.retain(|unit| allowed.contains(unit.unit_id.as_str()));
        }
        Ok(units)
    }
}

#[derive(Debug)]
pub struct NvidiaLeaseBinder<'a> {
    pub units: &'a [ResourceUnit],
}

impl LeaseBinder for NvidiaLeaseBinder<'_> {
    fn bind(&self, grants: &[Grant]) -> io::Result<BoundEnvironment> {
        let mut bound = BoundEnvironment::default();
        let mut visible: Vec<&str> = Vec::new();
        let mut limits: Vec<String> = Vec::new();
        let mut percentages: BTreeSet<u64> = BTreeSet::new();
        for grant in grants {
            let unit = self
                .units
                .iter()
                .find(|u| u.unit_id == grant.unit_id && u.kind == GPU)
                .ok_or_else(|| Error::other("Unknown GPU lease"))?;
            if !unit.unit_id.starts_with(NVIDIA_ID)
                || unit.unit_id.contains([',', '='])
                || visible.contains(&unit.unit_id.as_str())
                || grant.amount_micros > WHOLE
                || grant.amount_micros < WHOLE / 100
                || grant.memory_bytes > unit.memory_bytes
            {
                return Err(Error::other("Invalid GPU lease"));
            }
            if grant.amount_micros < WHOLE && (!unit.divisible || !cfg!(target_os = "linux")) {
                return Err(Error::other("Fractional GPU requires Linux MPS"));
            }
            percentages.insert(grant.amount_micros * 100 / WHOLE);
            visible.push(&unit.unit_id);
            if grant.memory_bytes > 0 && unit.divisible {
                let mib = grant.memory_bytes / MIB;
                if mib == 0 {
                    return Err(Error::other("GPU memory below one MiB"));
                }
                limits.push(format!("{}={mib}M", unit.unit_id));
            }
        }
        if percentages.len() > 1 {
            return Err(Error::other(
                "MPS thread percentage is shared by all devices in one process",
            ));
        }
        bound.env_vars.insert(VISIBLE.into(), visible.join(","));
        if let Some(percent) = percentages.first().filter(|p| **p < FULL_PERCENT) {
            bound.env_vars.insert(THREADS.into(), percent.to_string());
        }
        if !limits.is_empty() {
            bound.env_vars.insert(LIMIT.into(), limits.join(","));
        }
        Ok(bound)
    }
}
