//! The installed command uses the same schema and change feed as the server.
use crate::bindings::models::NoWorkRecord;
use dagnet_commands::admin::main::control_admin::control_admin;
use dagnet_commands::admin::main::run_admin::run_admin;
use dagnet_commands::admin::models::AdminDone;
use dagnet_commands::argv::main::flag::flag;
use dagnet_commands::argv::models::{Namespace, Stream};
use dagnet_commands::roles::main::open_admin_store::open_admin_store;
use dagnet_commands::roles::main::run_control_invocation::run_control_invocation;
use dagnet_commands::roles::main::run_store_migration::run_store_migration;
use dagnet_commands::server_config::main::control_database::control_database;
use dagnet_commands::server_config::main::control_database_variable::control_database_variable;
use dagnet_commands::server_config::main::read_publication_config::read_publication_config;
use dagnet_commands::terminal::main::write_output::write_output;
use dagnet_server::access::models::Action;
use dagnet_server::changes::main::resolve_changes::resolve_changes;
use dagnet_store::migrations::constants::DAGNET_SCHEMA;
use dagnet_store::migrations::main::apply_migrations::apply_migrations;
use dagnet_store::migrations::main::migrate::migrate;
use dagnet_store::migrations::main::plan_migration::plan_migration;
use dagnet_store::migrations::models::StorePlan;
use dagnet_store::store::errors::ControlError;
use dagnet_store::store::main::open_server_store::open_server_store;
use dagnet_store::store::main::open_store_with::open_store_with;
use dagnet_store::store::models::{ControlPool, ControlStore, StoreHost};
use dagnet_store::writer_summary::main::log_long_writer_hold::log_long_writer_hold;

const ADMIN: &str = "admin";
pub(super) const HOST: StoreHost = StoreHost {
    prefix: DAGNET_SCHEMA.prefix,
    writer_lock: (i32::from_be_bytes(*b"dgn_"), 1),
    resolve: resolve_changes,
    log_long_hold: log_long_writer_hold,
    stop_over_budget: |_| std::env::var("DAGNET_WRITER_CUTOFF").as_deref() == Ok("1"),
    log_line: log,
};

pub(super) fn log(line: &str) {
    drop(write_output(&[(Stream::Stderr, &format!("{line}\n"))]));
}

pub(super) fn url(
    args: &Namespace,
    config: &dagnet_commands::server_config::models::ServerConfig,
) -> Result<String, ControlError> {
    let variable = control_database_variable(args, &config.server, "DAGNET_CONTROL_DATABASE_URL");
    control_database(args, &variable, ".dagnet/control.sqlite3")
}

pub(crate) async fn open(url: &str, pool: ControlPool) -> Result<ControlStore, ControlError> {
    let store = open_server_store(url, (pool, HOST)).await?;
    migrate(&store, &DAGNET_SCHEMA).await?;
    Ok(store)
}

async fn apply(url: &str, dry_run: bool) -> Result<StorePlan, ControlError> {
    let store = open_store_with(url, HOST).await?;
    let plan = plan_migration(&store, &DAGNET_SCHEMA).await?;
    if !dry_run {
        apply_migrations(&store, &DAGNET_SCHEMA).await?;
    }
    Ok(plan)
}

async fn action(
    args: &Namespace,
    command: &str,
) -> Result<Option<AdminDone<NoWorkRecord>>, ControlError> {
    if command != ADMIN {
        return super::server::run(
            args,
            command == dagnet_commands::roles::constants::SCHEDULER_COMMAND,
        )
        .await
        .map(|()| None);
    }
    let operation = control_admin(
        args,
        |_, ids, job, reason| Ok((ids, job, reason)),
        |ids, target, reason| (ids, target, reason),
    )?;
    let target = url(args, &read_publication_config(args)?)?;
    let opening = open(&target, ControlPool::for_server(None, 0));
    let store = open_admin_store(opening, flag(args, "verbose")).await?;
    run_admin::<Action, _, _, _>(&store, "dgnk_", operation, async |_, _, _| {
        Err(ControlError::Invalid(
            "a local account or credential command is required".into(),
        ))
    })
    .await
    .map(Some)
}

pub(crate) fn control(args: &Namespace) -> Option<i32> {
    run_control_invocation(
        args,
        || dagnet_api::api::models::ControlContract::with_csrf_header("x-dgn-csrf"),
        |runtime| {
            run_store_migration(
                args,
                runtime,
                || url(args, &read_publication_config(args)?),
                apply,
            )
        },
        (action, |record: &NoWorkRecord, _| match *record {}),
    )
}
