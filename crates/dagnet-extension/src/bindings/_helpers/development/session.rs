//! Local-only control roles. Project discovery runs in a fresh interpreter on each reload.
use crate::bindings::_helpers::python::store::open;
use crate::bindings::_helpers::python::ui_assets::ui_assets;
use dagnet_api::api::models::ControlContract;
use dagnet_auth::credentials::{
    main::locations::development_location::development_location, models::AuditContext,
};
use dagnet_cli::dev_stop::models::{DevEnd, StopSwitch};
use dagnet_commands::dev_exposure::main::allowed_hosts::allowed_hosts;
use dagnet_commands::dev_exposure::main::connect_address::connect_address;
use dagnet_commands::dev_exposure::main::development_address::development_address;
use dagnet_commands::dev_exposure::main::exposure::exposure;
use dagnet_commands::dev_exposure::main::listens_beyond_loopback::listens_beyond_loopback;
use dagnet_commands::{
    argv::{
        main::{flag::flag, text::text},
        models::Namespace,
    },
    dev_screen::{
        models::{DevStep, ScreenAction, ScreenMessage},
        types::DevScreenParts,
    },
    dev_session::{
        main::supervise_development_roles::supervise_development_roles, models::DevRoles,
    },
};
use dagnet_core::redaction::main::redact_text::redact_text;
use dagnet_server::{
    api::{
        main::transport::{health_routes::health_routes, publish_development::publish_development},
        models::DevelopmentScope,
    },
    dev_events::models::DevEvent,
    health::{
        main::probe_control_database::probe_control_database,
        models::{Liveness, ServerHealth},
    },
    process::main::application::application,
    sandbox_workers::models::{LocalSandboxWorker, RunProcesses, SandboxWorkers},
    scheduler::{
        main::run_scheduler::run_scheduler,
        models::{AssetRunProcess, AssetScheduler, SchedulerState},
    },
};
use dagnet_store::{
    snapshots::models::{Source, Target},
    store::{
        errors::ControlError,
        models::{ControlPool, ControlStore},
    },
};
use std::{
    path::{Path, PathBuf},
    time::Duration,
};
use tokio::sync::{mpsc::UnboundedSender, watch};
use uuid::Uuid;

pub(super) async fn serve(
    (args, switch): (&Namespace, &'static StopSwitch),
    (root, target): (PathBuf, String),
    (interpreter, executable): (PathBuf, PathBuf),
    (messages, mut actions, _keys): DevScreenParts,
) -> Result<DevEnd, ControlError> {
    let listener = tokio::net::TcpListener::bind(development_address(args)?).await?;
    let address = listener.local_addr()?;
    let allowed = allowed_hosts(args)?;
    let schedule = !flag(args, "control_no_scheduler");
    let triggers = flag(args, "development_triggers");
    let finish = |step, detail| drop(messages.send(ScreenMessage::Finished { step, detail }));
    finish(DevStep::Config, target.clone());
    std::fs::create_dir_all(root.join(".dagnet"))?;
    let database = text(args, "development_store_url").unwrap_or_else(|| {
        root.join(".dagnet/control.sqlite3")
            .to_string_lossy()
            .into_owned()
    });
    let store = open(&database, ControlPool::for_server(None, 1)).await?;
    let context = AuditContext {
        actor: "local-development".into(),
        granting_role: "control-store-owner".into(),
        request_id: Uuid::now_v7(),
        ip_address: None,
    };
    let name = root.file_name().unwrap_or_default().to_string_lossy();
    let location_id =
        development_location(&store, (&root.to_string_lossy(), &name), &target, &context).await?;
    let scope = DevelopmentScope {
        location_id,
        target: target.clone(),
        triggers,
        principal_id: Uuid::nil(),
        allowed_hosts: allowed,
        listens_beyond_loopback: listens_beyond_loopback(args),
    };
    finish(DevStep::ControlStore, String::new());
    drop(messages.send(ScreenMessage::Location(location_id.to_string())));
    if let Some(warning) = exposure(address, &scope) {
        drop(messages.send(ScreenMessage::Exposed(warning)));
    }
    let endpoint = connect_address(address);
    let health = ServerHealth::new(env!("CARGO_PKG_VERSION"), schedule);
    health.control_succeeded(chrono::Utc::now());
    let router = application(
        health_routes().layer(axum::Extension(health.clone())),
        (Some(scope), address),
        (health.clone(), redact_text),
        (ui_assets(), || {
            ControlContract::with_csrf_header("x-dgn-csrf")
        }),
    );
    let (stop, signal) = watch::channel(false);
    let mut roles = DevRoles::default();
    let mut ended = signal.clone();
    roles.spawn(Some("control API"), async move {
        axum::serve(
            listener,
            router.into_make_service_with_connect_info::<std::net::SocketAddr>(),
        )
        .with_graceful_shutdown(async move {
            let _ = ended.changed().await;
        })
        .await?;
        Ok(())
    });
    finish(DevStep::Api, endpoint.to_string());
    let published = Target {
        location_id,
        target: target.clone(),
        allow_named_snapshots: false,
    };
    let compile = async || {
        publish(
            &store,
            &published,
            (&root, &interpreter, triggers),
            &messages,
        )
        .await
    };
    tokio::select! {result=compile()=>result?,reason=switch.requested()=>return Ok(DevEnd::Stopped(reason))}
    let url = format!("http://{endpoint}");
    if schedule {
        let sandbox_worker = LocalSandboxWorker {
            location: name.into_owned(),
            location_id,
            target,
            server_url: url.clone(),
            slots: std::num::NonZeroUsize::MIN,
            project_dir: root.clone(),
            executable,
            job_concurrency_caps: Default::default(),
            written: vec![],
        };
        let mut state = SchedulerState::new(health.server_id()).with_health(health.clone());
        let (session, heartbeat) = crate::bindings::_helpers::python::inventory::register(
            (&store, &mut state),
            (
                Default::default(),
                None,
                std::slice::from_ref(&sandbox_worker),
            ),
            signal.clone(),
        )
        .await?;
        roles.spawn(Some("worker inventory"), heartbeat);
        let run_processes = RunProcesses::<AssetRunProcess>::new(
            SandboxWorkers {
                local: vec![sandbox_worker],
                docker: vec![],
            },
            "DAGNET_CONTROL_DATABASE_URL".into(),
            (7, Duration::from_secs(600)),
        );
        let run_processes = run_processes.with_asset_host(None, Some((session, state.clone())));
        let control = store.clone();
        let shutdown = signal.clone();
        roles.spawn(Some("scheduler"), async move {
            run_scheduler::<AssetScheduler>(&control, state, shutdown, run_processes).await
        });
        finish(DevStep::Scheduler, String::new());
    }
    if schedule && triggers {
        roles.spawn(
            Some("sensors"),
            serve_sensors(
                store.clone(),
                (location_id, published.target.clone()),
                (interpreter.clone(), root.clone()),
                signal.clone(),
            ),
        );
    }
    let probe = Liveness::server(&store);
    let mut location_stop = signal.clone();
    roles.spawn(None, async move {
        probe_control_database(probe, health, signal).await;
        Ok(())
    });
    switch.mark_ready();
    let screen = messages.clone();
    roles.spawn(Some("location"), async move {
        loop {
            let action = tokio::select! {
                _ = location_stop.changed() => return Ok(()),
                Some(action) = actions.recv() => action,
            };
            match action {
                ScreenAction::Recompile => {
                    let result = tokio::select! {
                        _ = location_stop.changed() => return Ok(()),
                        result = publish(&store, &published, (&root, &interpreter, triggers), &screen) => result,
                    };
                    if let Err(error) = result {
                        drop(screen.send(ScreenMessage::ClientOutput(format!(
                            "Reload failed: {error}\n"
                        ))));
                    }
                }
                ScreenAction::OpenUi => {
                    dagnet_cli::person_login::main::open_browser::open_browser(&url);
                }
                ScreenAction::None => {}
            }
        }
    });
    Ok(supervise_development_roles(
        roles,
        (stop, switch),
        (async {}, |reason| DevEnd::Failed { reason }),
        &messages,
    )
    .await)
}

async fn publish(
    store: &ControlStore,
    target: &Target,
    (root, python, triggers): (&Path, &Path, bool),
    messages: &UnboundedSender<ScreenMessage>,
) -> Result<(), ControlError> {
    drop(messages.send(ScreenMessage::Started {
        step: DevStep::Compile,
        detail: String::new(),
    }));
    let output = tokio::process::Command::new(python)
        .current_dir(root)
        .args([
            "-I",
            "-B",
            "-c",
            "from dagnet.cli.main._development import development_snapshot; development_snapshot()",
            &target.target,
            if triggers { "running" } else { "paused" },
        ])
        .env_remove("DAGNET_CONTROL_DATABASE_URL")
        .env_remove("DAGNET_API_KEY")
        .env_remove("DAGNET_LOCATION_TOKEN")
        .env_remove("DAGNET_LOCATION_TOKEN_FILE")
        .env_remove("DAGNET_API_KEY_FILE")
        .env_remove("DAGNET_CONTROL_DATABASE_URL_FILE")
        .kill_on_drop(true)
        .output()
        .await?;
    if !output.status.success() {
        return Err(ControlError::Invalid(redact_text(
            &String::from_utf8_lossy(&output.stderr),
        )));
    }
    let (source, graph): (Source, serde_json::Value) = serde_json::from_slice(&output.stdout)
        .map_err(|error| ControlError::Invalid(error.to_string()))?;
    drop(messages.send(ScreenMessage::Finished {
        step: DevStep::Compile,
        detail: target.target.clone(),
    }));
    let (id, generation) = publish_development(store, target, (&source, graph)).await?;
    drop(
        messages.send(ScreenMessage::Triggers(
            if triggers {
                "project defaults"
            } else {
                "paused"
            }
            .into(),
        )),
    );
    drop(messages.send(ScreenMessage::Child(DevEvent::Published {
        generation,
        snapshot_id: id.to_string(),
    })));
    Ok(())
}

async fn serve_sensors(
    control: ControlStore,
    (location_id, target): (Uuid, String),
    (python, directory): (PathBuf, PathBuf),
    mut shutdown: watch::Receiver<bool>,
) -> Result<(), ControlError> {
    let session_id = Uuid::now_v7();
    let calls = async {
        loop {
            if let Some(work) = dagnet_server::sensors::main::poll_sensor::poll_sensor(
                &control,
                (location_id, &target),
                session_id,
            )
            .await?
            {
                let id = serde_json::from_value(work["evaluation"]["evaluation_id"].clone())
                    .map_err(|e| ControlError::Invalid(e.to_string()))?;
                let outcome = crate::bindings::_helpers::python::sensor::invoke(
                    (&python, &directory),
                    work.clone(),
                    dagnet_server::sensors::constants::MAX_SENSOR_TIMEOUT_SECONDS + 300,
                )
                .await
                .unwrap_or_else(|error| {
                    dagnet_server::sensors::models::SensorFunctionOutcome::Failed {
                        error: error.to_string(),
                    }
                });
                let answer = dagnet_server::sensors::models::SensorAnswer {
                    session_id,
                    claim_id: serde_json::from_value(work["claim_id"].clone())
                        .map_err(|e| ControlError::Invalid(e.to_string()))?,
                    outcome,
                };
                dagnet_server::platform::main::work::complete_location_work::complete_location_work::<dagnet_server::sensors::models::SensorWork>(&control,(location_id,id),(&answer,&())).await?;
            } else {
                tokio::time::sleep(Duration::from_secs(1)).await;
            }
        }
    };
    tokio::select! {_=shutdown.changed()=>Ok(()),result=calls=>result}
}
