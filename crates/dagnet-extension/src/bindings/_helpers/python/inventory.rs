//! A single advertisement for all local launchers on one execution host.

use dagnet_commands::server_config::models::Hardware;
use dagnet_control::inventory::main::advertise::advertise;
use dagnet_control::inventory::main::withdraw::withdraw;
use dagnet_control::inventory::models::Unit;
use dagnet_store::store::{errors::ControlError, models::ControlStore};
use pyo3::{
    Py, PyAny, PyResult, Python,
    types::{PyAnyMethods, PyDict, PyDictMethods},
};
use tokio::sync::watch;
use tokio::time::{Duration, MissedTickBehavior};
use uuid::Uuid;

pub(crate) async fn register(
    store: &ControlStore,
    (settings, id, launchers): (
        Hardware,
        Option<Uuid>,
        &[dagnet_server::launchers::models::LocalLauncher],
    ),
    mut stopped: watch::Receiver<bool>,
) -> Result<impl Future<Output = Result<(), ControlError>> + Send + 'static, ControlError> {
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
    let session = advertise(store, (host, None), &units).await?;
    let control = store.clone();
    Ok(async move {
        let mut interval = tokio::time::interval(Duration::from_secs(10));
        interval.set_missed_tick_behavior(MissedTickBehavior::Skip);
        interval.tick().await;
        loop {
            tokio::select! {
                _ = stopped.changed() => return withdraw(&control, session).await,
                _ = interval.tick() => {
                    let units;
                    (probes, units) = read(probes).await?;
                    advertise(&control, (host, Some(session)), &units).await?;
                }
            }
        }
    })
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
