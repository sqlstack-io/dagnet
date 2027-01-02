//! Opt-in measurements for installed-server tests. Never expand bound parameters.

use std::fs::{File, OpenOptions};
use std::io::Write;
use std::sync::{LazyLock, OnceLock};

use rusqlite::StatementStatus;
use rusqlite::trace::{TraceEvent, TraceEventCodes};
use serde_json::{Value, json};

static OUTPUT: LazyLock<Option<std::io::Result<File>>> = LazyLock::new(|| {
    let path = std::env::var_os("DAGNET_TEST_STATEMENTS").filter(|path| !path.is_empty())?;
    Some(OpenOptions::new().create(true).append(true).open(path))
});
static FAILURE: OnceLock<std::io::Error> = OnceLock::new();

pub(crate) fn enabled() -> std::io::Result<bool> {
    match OUTPUT.as_ref() {
        None => Ok(false),
        Some(Err(error)) => Err(std::io::Error::other(error.to_string())),
        Some(Ok(_)) => match FAILURE.get() {
            Some(error) => Err(std::io::Error::other(error.to_string())),
            None => Ok(true),
        },
    }
}

pub(crate) fn install(connection: &rusqlite::Connection) -> std::io::Result<()> {
    if enabled()? {
        connection.trace_v2(
            TraceEventCodes::SQLITE_TRACE_PROFILE,
            Some(|event| {
                if let TraceEvent::Profile(statement, _) = event {
                    record(json!({
                        "store": "sqlite", "sql": statement.sql(),
                        "steps": statement.get_status(StatementStatus::VmStep),
                        "fullscan": statement.get_status(StatementStatus::FullscanStep),
                    }));
                }
            }),
        );
    }
    Ok(())
}

pub(crate) fn record(mut entry: Value) {
    if let Some(Ok(output)) = OUTPUT.as_ref() {
        entry["at"] = chrono::Utc::now().timestamp_millis().into();
        entry["pid"] = std::process::id().into();
        let mut line = entry.to_string();
        line.push('\n');
        match (&*output).write(line.as_bytes()) {
            Ok(count) if count == line.len() => return,
            Ok(_) => FAILURE.get_or_init(|| std::io::Error::other("Incomplete statement trace")),
            Err(error) => FAILURE.get_or_init(|| error),
        };
    }
}
