//! The installed command uses the same schema and change feed as the server.
use dagnet_commands::argv::main::text::text;
use dagnet_commands::argv::models::{Namespace, Stream};
use dagnet_commands::roles::main::run_store_migration::run_store_migration;
use dagnet_commands::roles::main::scheduler_runtime::scheduler_runtime;
use dagnet_commands::server_config::main::control_database::control_database;
use dagnet_commands::server_config::main::control_database_variable::control_database_variable;
use dagnet_commands::server_config::main::read_server_config::read_server_config;
use dagnet_commands::terminal::main::write_output::write_output;
use dagnet_server::changes::main::resolve_changes::resolve_changes;
use dagnet_store::migrations::constants::DAGNET_SCHEMA;
use dagnet_store::migrations::main::migrate::migrate;
use dagnet_store::migrations::main::plan_migration::plan_migration;
use dagnet_store::migrations::models::StorePlan;
use dagnet_store::store::errors::ControlError;
use dagnet_store::store::main::open_store_with::open_store_with;
use dagnet_store::store::models::StoreHost;
use dagnet_store::writer_summary::main::log_long_writer_hold::log_long_writer_hold;

const HOST: StoreHost = StoreHost {
    prefix: DAGNET_SCHEMA.prefix,
    writer_lock: (i32::from_be_bytes(*b"dgn_"), 1),
    resolve: resolve_changes,
    log_long_hold: log_long_writer_hold,
    stop_over_budget: |_| std::env::var("DAGNET_WRITER_CUTOFF").as_deref() == Ok("1"),
    log_line: log,
};

fn log(line: &str) {
    drop(write_output(&[(Stream::Stderr, &format!("{line}\n"))]));
}

fn url(args: &Namespace) -> Result<String, ControlError> {
    let config = read_server_config(args)?;
    let variable = control_database_variable(args, &config.server, "DAGNET_CONTROL_DATABASE_URL");
    control_database(args, &variable, ".dagnet/control.sqlite3")
}

async fn apply(url: &str, dry_run: bool) -> Result<StorePlan, ControlError> {
    let store = open_store_with(url, HOST).await?;
    let plan = plan_migration(&store, &DAGNET_SCHEMA).await?;
    if !dry_run {
        migrate(&store, &DAGNET_SCHEMA).await?;
    }
    Ok(plan)
}

pub(crate) fn migration(args: &Namespace) -> Option<i32> {
    if text(args, "server_command").as_deref() != Some("migrate") {
        return None;
    }
    Some(match scheduler_runtime() {
        Ok(runtime) => run_store_migration(args, &runtime, || url(args), apply),
        Err(error) => {
            log(&format!("Control service failed to start: {error}"));
            1
        }
    })
}
