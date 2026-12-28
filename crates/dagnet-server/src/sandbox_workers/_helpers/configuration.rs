use crate::sandbox_workers::models::LaunchRetry;
use std::collections::hash_map::RandomState;
use std::hash::BuildHasher;
use std::time::Duration;

use std::collections::BTreeSet;

use dagnet_auth::credentials::main::locations::location_named::location_named;
use dagnet_store::store::errors::ControlError;
use dagnet_store::store::models::ControlStore;

use uuid::Uuid;

use crate::sandbox_workers::models::{SandboxWorker, SandboxWorkerScope, SandboxWorkers};

impl<'a> SandboxWorker<'a> {
    pub fn scope(self) -> SandboxWorkerScope<'a> {
        match self {
            Self::Local(location) => SandboxWorkerScope {
                location_id: location.location_id,
                target: &location.target,
                server_url: &location.server_url,
                max_task_processes: location.max_task_processes,
                pool_caps: &location.pool_caps,
            },
            Self::Docker(location) => SandboxWorkerScope {
                location_id: location.location_id,
                target: &location.target,
                server_url: &location.server_url,
                max_task_processes: location.max_task_processes,
                pool_caps: &location.pool_caps,
            },
        }
    }
}

impl SandboxWorkers {
    /// How many task processes all sandbox workers together may run at once.
    pub fn max_task_processes(&self) -> usize {
        self.locations()
            .map(|sandbox_worker| sandbox_worker.scope().max_task_processes.get())
            .sum()
    }

    pub fn locations(&self) -> impl Iterator<Item = SandboxWorker<'_>> {
        self.local
            .iter()
            .map(SandboxWorker::Local)
            .chain(self.docker.iter().map(SandboxWorker::Docker))
    }

    pub fn dispatch_scopes(&self) -> BTreeSet<(Uuid, String)> {
        self.locations()
            .map(|location| {
                let scope = location.scope();
                (scope.location_id, scope.target.to_owned())
            })
            .collect()
    }
}

impl SandboxWorkers {
    /// Each sandbox worker names one existing location; the server reads them once, so a new location needs a restart.
    pub async fn resolve_locations(
        &mut self,
        store: &ControlStore,
        cli: &str,
    ) -> Result<(), ControlError> {
        let names =
            self.local
                .iter_mut()
                .map(|sandbox_worker| (&sandbox_worker.location, &mut sandbox_worker.location_id))
                .chain(self.docker.iter_mut().map(|sandbox_worker| {
                    (&sandbox_worker.location, &mut sandbox_worker.location_id)
                }));
        for (name, location_id) in names {
            *location_id = location_named(store, name).await?.ok_or_else(|| {
                ControlError::Invalid(format!(
                    "sandbox worker location '{name}' does not exist; create it with \
                 `{cli} admin create-location {name}`, then restart the server"
                ))
            })?;
        }
        Ok(())
    }

    pub fn validate_configuration(&self, scheduler_enabled: bool) -> Result<(), ControlError> {
        if !scheduler_enabled && self.locations().next().is_some() {
            return Err(ControlError::Invalid(
                "sandbox workers require the embedded scheduler".into(),
            ));
        }
        for location in &self.local {
            if !location.project_dir.is_absolute()
                || !location.project_dir.is_dir()
                || !location.executable.is_absolute()
                || !location.executable.is_file()
            {
                return Err(ControlError::Invalid("local sandbox workers require unique location/target scopes and existing absolute project/executable paths".into()));
            }
        }
        let mut scopes: BTreeSet<(&str, &str)> = BTreeSet::new();
        let named = self
            .local
            .iter()
            .map(|sandbox_worker| {
                (
                    sandbox_worker.location.as_str(),
                    sandbox_worker.target.as_str(),
                )
            })
            .chain(self.docker.iter().map(|sandbox_worker| {
                (
                    sandbox_worker.location.as_str(),
                    sandbox_worker.target.as_str(),
                )
            }));
        for (name, target) in named {
            if name.trim().is_empty() || target.trim().is_empty() || !scopes.insert((name, target))
            {
                return Err(ControlError::Invalid(
                    "sandbox workers require a location name and unique location/target scopes"
                        .into(),
                ));
            }
        }
        for location in &self.docker {
            if !location.socket.is_absolute()
                || location.location_container.trim().is_empty()
                || location.executable.trim().is_empty()
            {
                return Err(ControlError::Invalid("Docker sandbox workers require an absolute socket path, location container and executable".into()));
            }
            let run = &location.run;
            if run
                .cpus
                .is_some_and(|cpus| !cpus.is_normal() || cpus.is_sign_negative())
                || run.pids == Some(0)
                || run
                    .cgroup_parent
                    .as_deref()
                    .is_some_and(|path| path.trim().is_empty())
            {
                return Err(ControlError::Invalid(format!(
                    "sandbox worker location '{}' run settings require positive cpus and pids and a non-blank cgroup_parent",
                    location.location
                )));
            }
            let retry = &location.launch_retry;
            let delay = 0.0..=86_400.0;
            if retry.max_attempts < 1
                || !delay.contains(&retry.initial_delay_seconds)
                || !(1.0..=f64::MAX).contains(&retry.backoff_multiplier)
                || !delay.contains(&retry.max_delay_seconds)
                || !delay.contains(&retry.max_elapsed_seconds)
            {
                return Err(ControlError::Invalid(format!(
                    "sandbox worker location '{}' launch_retry requires max_attempts of at least 1, delays from 0 to 86400 seconds and a finite backoff_multiplier of at least 1",
                    location.location
                )));
            }
            if let (Some(memory), Some(ceiling)) = (run.memory, run.max_memory)
                && memory > ceiling
            {
                return Err(ControlError::Invalid(format!(
                    "sandbox worker location '{}' run memory exceeds its max_memory",
                    location.location
                )));
            }
        }
        Ok(())
    }
}
impl LaunchRetry {
    /// The wait before the launch after `failed_attempts` failed ones: exponential back-off, capped, and jittered uniformly over the whole delay as `RetryPolicy` jitters.
    pub fn wait(&self, failed_attempts: u32) -> Duration {
        let growth: f64 = self
            .backoff_multiplier
            .powi(i32::try_from(failed_attempts.saturating_sub(1)).unwrap_or(i32::MAX));
        let delay: f64 = (self.initial_delay_seconds * growth).min(self.max_delay_seconds);
        let fraction: f64 = if self.jitter {
            (RandomState::new().hash_one(failed_attempts) >> 11) as f64 / (1_u64 << 53) as f64
        } else {
            1.0
        };
        Duration::from_secs_f64((delay * fraction).max(0.0))
    }
}
