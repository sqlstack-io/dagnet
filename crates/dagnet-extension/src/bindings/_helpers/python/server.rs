//! Bring up the listener before the database, then hand it to the control API.
use crate::bindings::_helpers::python::standalone_host::person_layers;
use crate::bindings::_helpers::python::store::{log, open, url};
use crate::bindings::_helpers::python::ui_assets::ui_assets;
use crate::bindings::models::StandaloneFacts;
use axum::Extension;
use dagnet_commands::argv::main::flag::flag;
use dagnet_commands::argv::models::Namespace;
use dagnet_commands::roles::main::supervise_control_roles::supervise_control_roles;
use dagnet_commands::roles::main::{
    open_store_waiting::open_store_waiting, shutdown_signal::shutdown_signal,
    start_standby::start_standby,
};
use dagnet_commands::server_config::main::{
    control_address::control_address, read_publication_config::read_publication_config,
};
use dagnet_core::redaction::main::redact_text::redact_text;
use dagnet_server::api::main::transport::publication_routes::publication_routes;
use dagnet_server::api::main::transport::publication_targets::publication_targets;
use dagnet_server::api::main::transport::standalone_openapi_document::standalone_openapi_document;
use dagnet_server::api::main::transport::{
    health_routes::health_routes, serve_standby::serve_standby,
};
use dagnet_server::api::models::MachineRelease;
use dagnet_server::health::main::probe_control_database::probe_control_database;
use dagnet_server::health::models::{Liveness, ServerHealth};
use dagnet_server::platform::main::maintenance::retain_control::retain_control;
use dagnet_server::platform::main::maintenance::run_maintenance::run_maintenance;
use dagnet_server::platform::models::ControlRetention;
use dagnet_server::process::main::{application::application, serve_http::serve_http};
use dagnet_server::run_output::main::open_output_store::open_output_store;
use dagnet_server::run_output::main::prune_run_output::prune_run_output;
use dagnet_server::scheduler::{
    main::run_scheduler::run_scheduler,
    models::{AssetScheduler, SchedulerState},
};
use dagnet_store::store::errors::ControlError;
use dagnet_store::store::models::ControlPool;
use tokio::sync::watch;
use tokio::task::JoinSet;

pub(super) async fn run(args: &Namespace, standalone: bool) -> Result<(), ControlError> {
    let mut config = read_publication_config(args)?;
    let authentication =
        dagnet_commands::server_config::main::control_authentication::control_authentication(
            args, &config,
        )?;
    let policy = dagnet_server::api::models::CliLoginPolicy {
        allow_http_login: config.server.allow_http_login,
        session_minutes: config.server.cli_session_minutes,
    };
    let scheduler = standalone
        || !flag(args, "control_no_scheduler") && config.server.scheduler.unwrap_or(true);
    config.sandbox_workers.validate_configuration(scheduler)?;
    if !config.sandbox_workers.docker.is_empty() {
        return Err(ControlError::Invalid(
            "Asset runs require a local sandbox worker".into(),
        ));
    }
    dagnet_server::sandbox_workers::main::check_executable_releases::check_executable_releases(
        &config.sandbox_workers,
        ("DagNet", "dgn ", env!("CARGO_PKG_VERSION")),
    )
    .await?;
    let health = ServerHealth::new(env!("CARGO_PKG_VERSION"), scheduler);
    let standby = match control_address(args, standalone, &config.server)? {
        None => None,
        Some(address) => Some(
            start_standby(address, &health, |listener, health, end| {
                serve_standby(listener, health, (ui_assets(), redact_text), async move {
                    drop(end.await);
                })
            })
            .await?,
        ),
    };
    let pool = ControlPool::for_server(
        config.server.database_connections,
        config.sandbox_workers.slots(),
    );
    let target = url(args, &config)?;
    let shutdown = shutdown_signal();
    tokio::pin!(shutdown);
    let store = tokio::select! {
        result = &mut shutdown => return result,
        opened = open_store_waiting(&health, &target, pool.connections, async || open(&url(args, &config)?, pool).await) => opened?,
    };
    health.control_succeeded(chrono::Utc::now());
    let output = configured_output(&store, config.output)?;
    let stale_claim_timeout = config.server.stale_claim_timeout.as_deref().map_or(
        Ok(dagnet_server::lost_runs::models::StaleClaimTimeout::default()),
        dagnet_server::lost_runs::models::StaleClaimTimeout::parse,
    )?;
    let (stop, stopped) = watch::channel(false);
    let mut roles = JoinSet::new();
    let run_output_days = config
        .retention
        .run_output_days
        .or(config.retention.run_log_days)
        .unwrap_or(14);
    let control_retention = control_retention(&config.retention)?;
    let targets = publication_targets(config.targets.unwrap_or_default())?;
    let api = if let Some(standby) = standby {
        let address = standby.listener.local_addr()?;
        let people = crate::bindings::_helpers::python::sign_in::routes(
            &store,
            authentication,
            address,
            targets.clone(),
        )
        .await?;
        let people = person_layers(
            people
                .layer(Extension(policy))
                .layer(Extension(stale_claim_timeout)),
            &store,
            (&mut roles, stopped.clone()),
            (
                StandaloneFacts {
                    scheduler,
                    run_output_days: i64::from(run_output_days),
                    control_retention,
                },
                config.server.attention_snooze.as_deref(),
            ),
        )
        .await?;
        Some((standby, address, targets.clone(), people))
    } else {
        None
    };
    let (dispatch, leadership) = watch::channel(None);
    let job_concurrency_caps = if scheduler {
        if run_output_days == 0 {
            return Err(ControlError::Invalid(
                "Run output retention must be at least one day".into(),
            ));
        }
        log("Starting scheduler...");
        config
            .sandbox_workers
            .resolve_locations(&store, "dgn")
            .await?;
        let hours = environment_hours(&config.retention)?;
        let grace = config.server.max_cancel_grace.as_deref().map_or(
            Ok(std::time::Duration::from_secs(600)),
            dagnet_server::run_process::main::parse_max_cancel_grace::parse_max_cancel_grace,
        )?;
        let mut state = SchedulerState::new(health.server_id())
            .with_health(health.clone())
            .with_remote_dispatch(dispatch)
            .with_placement_timeout(config.server.placement_timeout.as_deref())?;
        let placement = super::inventory::start_local(
            (&store, &mut state),
            (
                config.hardware,
                config.host_id,
                &config.sandbox_workers.local,
            ),
            (&mut roles, stopped.clone()),
        )
        .await?
        .map(|session| (session, state.clone()));
        let variable = dagnet_commands::server_config::main::control_database_variable::control_database_variable(args, &config.server, "DAGNET_CONTROL_DATABASE_URL");
        let run_processes = dagnet_server::sandbox_workers::models::RunProcesses::<
            dagnet_server::scheduler::models::AssetRunProcess,
        >::new(
            config.sandbox_workers,
            variable,
            (config.retention.snapshot_files_days.unwrap_or(7), grace),
        )
        .with_unused_environment_hours(hours)
        .with_asset_host(Some(output.clone()), placement);
        let job_concurrency_caps = run_processes.job_concurrency_caps();
        let control = store.clone();
        let signal = stopped.clone();
        roles.spawn(async move {
            run_scheduler::<AssetScheduler>(&control, state, signal, run_processes).await
        });
        prune_output_hourly(
            &mut roles,
            (&store, &output),
            (stopped.clone(), run_output_days),
        );
        maintain(
            &mut roles,
            &store,
            (stopped.clone(), control_retention),
            (targets, config.retention.named_snapshot_days.unwrap_or(30)),
        );
        job_concurrency_caps
    } else {
        dagnet_server::declarations::models::ServerJobConcurrencyCaps::default()
    };
    check_in(&mut roles, (&store, &health), (stopped.clone(), scheduler));
    let Some((standby, address, targets, people)) = api else {
        return supervise_control_roles(roles, stop, || {}).await;
    };
    let release = MachineRelease {
        product: "DagNet",
        header: "x-dagnet-version",
        version: || Some(env!("CARGO_PKG_VERSION")),
    };
    let routes = application(
        health_routes()
            .merge(people.layer(Extension(job_concurrency_caps.clone())))
            .layer(Extension(Some(output)))
            .layer(Extension(health.clone()))
            .merge(
                dagnet_server::api::main::transport::worker_routes::worker_routes(
                    release,
                    pyo3::Python::attach(|py| {
                        let version = py.version_info();
                        format!("{}.{}", version.major, version.minor)
                    }),
                    targets.clone(),
                )
                .layer(Extension((
                    leadership,
                    job_concurrency_caps,
                    config.server.placement_timeout,
                ))),
            )
            .merge(publication_routes(&store, release, targets))
            .with_state(store.clone()),
        (None, address),
        (health.clone(), redact_text),
        (ui_assets(), standalone_openapi_document),
    );
    let probe = Liveness::server(&store);
    roles.spawn(async move {
        probe_control_database(probe, health, stopped).await;
        Ok(())
    });
    let (end, ended) = tokio::sync::oneshot::channel();
    let halt = stop.clone();
    let result = {
        let api = serve_http(
            (standby.listener, routes),
            (
                move || {
                    let _ = standby.end.send(());
                    log(&format!("Control API ready: {address}"));
                },
                async move {
                    drop(ended.await);
                },
                stop,
            ),
            &mut roles,
        );
        tokio::pin!(api);
        tokio::select! {
            result = &mut api => result,
            result = shutdown => {
                let _ = end.send(());
                api.await?;
                result
            }
        }
    };
    halt.send_replace(true);
    while let Some(joined) = roles.join_next().await {
        joined??;
    }
    result
}

/// `[retention] run_summary_days`, `scheduler_event_days` and `heartbeat_days`, at least a day each; a run summary outlives the run's log, so by default it is kept for 90 days or `run_log_days`, whichever is longer.
fn control_retention(
    retention: &dagnet_cli::server_config::models::RetentionSection,
) -> Result<ControlRetention, ControlError> {
    let default = dagnet_server::platform::constants::DEFAULT_CONTROL_RETENTION_DAYS;
    if retention.named_snapshot_days == Some(0) {
        return Err(ControlError::Invalid(
            "retention.named_snapshot_days must be at least one day".into(),
        ));
    }
    let run_log_days = retention.run_log_days.unwrap_or(14);
    let run_summary_days = retention
        .run_summary_days
        .unwrap_or(default.max(run_log_days));
    let scheduler_event_days = retention.scheduler_event_days.unwrap_or(default);
    let heartbeat_days = retention
        .heartbeat_days
        .unwrap_or(dagnet_server::platform::constants::DEFAULT_HEARTBEAT_DAYS);
    match (run_summary_days, scheduler_event_days.min(heartbeat_days)) {
        (0, _) | (_, 0) => Err(ControlError::Invalid(
            "[retention] run_summary_days, scheduler_event_days and heartbeat_days must each be at least one day"
                .into(),
        )),
        (days, _) if days < run_log_days => Err(ControlError::Invalid(format!(
            "[retention] run_summary_days ({days}) must be at least run_log_days ({run_log_days}), so a run outlives its log"
        ))),
        _ => Ok(ControlRetention {
            run_summary_days,
            scheduler_event_days,
            heartbeat_days,
        }),
    }
}

fn configured_output(
    store: &dagnet_store::store::models::ControlStore,
    output: dagnet_cli::server_config::models::OutputSection,
) -> Result<dagnet_server::run_output::models::OutputStore, ControlError> {
    use dagnet_store::store::models::ControlStore;
    let url = match output.store {
        Some(url) => url,
        None => {
            let folder = match store {
                ControlStore::Sqlite(db) => db.path.with_file_name("output"),
                ControlStore::Postgres(_) => std::env::var_os("XDG_STATE_HOME")
                    .map(std::path::PathBuf::from)
                    .filter(|path| path.is_absolute())
                    .or_else(|| std::env::home_dir().map(|home| home.join(".local/state")))
                    .ok_or_else(|| {
                        ControlError::Invalid("Set [output] store in server.toml".into())
                    })?
                    .join("dagnet/output"),
            };
            format!("file://{}", folder.display())
        }
    };
    open_output_store(
        url,
        dagnet_cli::server_config::main::bytes_setting::bytes_setting(
            &output.max_bytes_per_run,
            "[output] max_bytes_per_run",
        )
        .map_err(ControlError::Invalid)?,
    )
}

/// `[retention] unused_environment_hours`, a day unless set; at least an hour.
fn environment_hours(
    retention: &dagnet_cli::server_config::models::RetentionSection,
) -> Result<u16, ControlError> {
    match retention.unused_environment_hours {
        Some(0) => Err(ControlError::Invalid(
            "[retention] unused_environment_hours must be at least one hour".into(),
        )),
        hours => Ok(hours.unwrap_or(
            dagnet_server::sandbox_workers::constants::DEFAULT_UNUSED_ENVIRONMENT_HOURS,
        )),
    }
}

/// Checks this server in every 30 seconds until it stops, for the Locations page's last check-in.
fn check_in(
    roles: &mut JoinSet<Result<(), ControlError>>,
    (store, health): (&dagnet_store::store::models::ControlStore, &ServerHealth),
    (signal, scheduler): (watch::Receiver<bool>, bool),
) {
    let (control, server) = (store.clone(), health.clone());
    roles.spawn(async move {
        dagnet_server::platform::main::maintenance::run_heartbeat::run_heartbeat(
            &control,
            |transaction, installation_id| {
                let server = server.clone();
                async move {
                    dagnet_server::platform::main::maintenance::server_heartbeat::server_heartbeat(
                        transaction,
                        installation_id,
                        (&server, scheduler),
                    )
                    .await
                }
            },
            log,
            signal,
        )
        .await
    });
}

/// Runs maintenance, with control retention as its retention step, until the server stops.
fn maintain(
    roles: &mut JoinSet<Result<(), ControlError>>,
    store: &dagnet_store::store::models::ControlStore,
    (signal, control_retention): (watch::Receiver<bool>, ControlRetention),
    (targets, days): (dagnet_server::api::types::PublicationTargets, u16),
) {
    let control = store.clone();
    roles.spawn(async move {
        run_maintenance(
            &control,
            || async { Ok(()) },
            || async {
                super::retirement::retire(&control, &targets, days).await?;
                retain_control(&control, control_retention, &[])
                    .await
                    .map(|_| 0)
            },
            (|_| {}, log, signal),
        )
        .await
    });
}

/// Deletes run output past `days` every hour until the server stops.
fn prune_output_hourly(
    roles: &mut JoinSet<Result<(), ControlError>>,
    (store, output): (
        &dagnet_store::store::models::ControlStore,
        &dagnet_server::run_output::models::OutputStore,
    ),
    (mut signal, days): (watch::Receiver<bool>, u16),
) {
    let (control, files) = (store.clone(), output.clone());
    roles.spawn(async move {
        let mut interval = tokio::time::interval(std::time::Duration::from_secs(3600));
        loop {
            tokio::select! {
                _ = signal.changed() => return Ok(()),
                _ = interval.tick() => {
                    while !*signal.borrow() && prune_run_output(&control, &files, days).await > 0 {
                        tokio::task::yield_now().await;
                    }
                }
            }
        }
    });
}
