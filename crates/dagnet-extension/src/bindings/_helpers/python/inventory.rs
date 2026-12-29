//! A single advertisement for all local launchers on one execution host.

use dagnet_commands::server_config::models::Hardware;
use dagnet_control::inventory::constants::SESSION_TTL;
use dagnet_control::inventory::main::advertise::advertise;
use dagnet_control::inventory::main::withdraw::withdraw;
use dagnet_control::inventory::models::Unit;
use dagnet_server::scheduler::models::SchedulerState;
use dagnet_store::causes::main::control_outage::control_outage;
use dagnet_store::store::{errors::ControlError, models::ControlStore};
use pyo3::{
    Py, PyAny, PyResult, Python,
    types::{PyAnyMethods, PyDict, PyDictMethods},
};
use tokio::sync::watch;
use tokio::time::{Duration, Instant, MissedTickBehavior};
use uuid::Uuid;

pub(super) async fn start_local(
    (store, state): (&ControlStore, &mut SchedulerState),
    config: (
        Hardware,
        Option<Uuid>,
        &[dagnet_server::launchers::models::LocalLauncher],
    ),
    (roles, stopped): (
        &mut tokio::task::JoinSet<Result<(), ControlError>>,
        watch::Receiver<bool>,
    ),
) -> Result<Option<Uuid>, ControlError> {
    if config.2.is_empty() {
        return Ok(None);
    }
    let (session, heartbeat) = register((store, state), config, stopped).await?;
    roles.spawn(heartbeat);
    Ok(Some(session))
}

pub(crate) async fn register(
    (store, state): (&ControlStore, &mut SchedulerState),
    (settings, id, launchers): (
        Hardware,
        Option<Uuid>,
        &[dagnet_server::launchers::models::LocalLauncher],
    ),
    mut stopped: watch::Receiver<bool>,
) -> Result<
    (
        Uuid,
        impl Future<Output = Result<(), ControlError>> + Send + 'static,
    ),
    ControlError,
> {
    for path in &settings.paths {
        let directory = path.canonicalize()?;
        for launcher in launchers {
            if directory.starts_with(launcher.project_dir.canonicalize()?) {
                return Err(ControlError::Invalid(format!(
                    "Hardware folder {} must be outside the project",
                    path.display()
                )));
            }
        }
    }
    let (host, probes) = tokio::task::spawn_blocking(move || {
        Python::attach(|py| -> PyResult<_> {
            let class = py
                .import("dagnet.resources.classes.host_inventory")?
                .getattr("HostInventory")?;
            let kwargs = PyDict::new(py);
            kwargs.set_item("paths", settings.paths)?;
            kwargs.set_item("labels", settings.labels)?;
            let host = match id {
                Some(id) => id.to_string(),
                None => class.call_method0("host_id")?.extract()?,
            };
            Ok((host, class.call((), Some(&kwargs))?.unbind()))
        })
    })
    .await?
    .map_err(|error| ControlError::Invalid(format!("Cannot load hardware probes: {error}")))?;
    let host = Uuid::parse_str(&host).map_err(|error| ControlError::Invalid(error.to_string()))?;
    let (mut probes, units) = read(probes).await?;
    state.recover_capacity(store, host, launchers).await?;
    let mut deadline = Instant::now() + SESSION_TTL;
    let session = advertise(store, (host, None), &units).await?;
    let control = store.clone();
    Ok((session, async move {
        let mut interval = tokio::time::interval(Duration::from_secs(10));
        interval.set_missed_tick_behavior(MissedTickBehavior::Skip);
        interval.tick().await;
        loop {
            let expired = tokio::time::sleep_until(deadline);
            let refresh = async {
                interval.tick().await;
                let (next, units) = read(probes).await?;
                let started = Instant::now();
                match advertise(&control, (host, Some(session)), &units).await {
                    Ok(_) => deadline = started + SESSION_TTL,
                    Err(error) if error.transient() || control_outage(&error) => {
                        interval.reset_after(Duration::from_secs(1));
                    }
                    Err(error) => return Err(error),
                }
                Ok(next)
            };
            probes = tokio::select! {
                biased;
                _ = stopped.changed() => return withdraw(&control, session).await,
                _ = expired => return Err(ControlError::Invalid(format!("sandbox worker session for host {host} expired without a heartbeat"))),
                result = refresh => result?,
            };
        }
    }))
}

async fn read(probes: Py<PyAny>) -> Result<(Py<PyAny>, Vec<Unit>), ControlError> {
    tokio::task::spawn_blocking(move || {
        let data: String = Python::attach(|py| probes.bind(py).call_method0("read")?.extract())
            .map_err(|error| {
                ControlError::Invalid(format!("Cannot read worker capacity: {error}"))
            })?;
        let units = serde_json::from_str(&data)
            .map_err(|error| ControlError::Invalid(error.to_string()))?;
        Ok((probes, units))
    })
    .await?
}
