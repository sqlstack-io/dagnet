//! Indexes a PostgreSQL store builds without blocking writes, outside any transaction and one opener at a time.

use sqlx_core::connection::Connection as _;

use crate::store::_helpers::postgres_pool::{
    answer_deadline, build_index, connection_lost, locked_session, logged, within,
};
use crate::store::constants::EVERY_INDEX;
use crate::store::errors::ControlError;
use crate::store::models::{ControlStore, TransactionMode};

/// Build each `(name, statement)` index a PostgreSQL store lacks, in order, on a session taken out of the pool and held to the migration limit, and return the first failure. One opener builds at a time: it holds a session advisory lock derived from the host's writer lock, and an opener that can't take it leaves the builds to the holder and logs the ones it needed, since the holder may have listed fewer. A valid index is left alone without touching its table, and an invalid one, which an interrupted or failed build leaves, is dropped and built again. Each failed index is logged and the next one is still tried, unless the connection broke; the next open tries the failed ones again. A SQLite store has nothing to build here.
pub async fn build_concurrent_indexes(
    store: &ControlStore,
    builds: &[(String, String)],
) -> Option<ControlError> {
    let ControlStore::Postgres(postgres) = store else {
        return None;
    };
    if builds.is_empty() {
        return None;
    }
    let deadline = answer_deadline(TransactionMode::Migrate);
    let mut session = match locked_session(postgres, deadline).await {
        Ok(Some(session)) => session,
        Ok(None) => {
            let names: Vec<&str> = builds.iter().map(|(name, _)| name.as_str()).collect();
            (postgres.host.log_line)(&format!(
                "concurrent_index_build_skipped indexes={} reason=another_opener_building retry=next_open",
                names.join(",")
            ));
            return None;
        }
        Err(error) => return Some(logged(postgres, EVERY_INDEX, error)),
    };
    let mut first: Option<ControlError> = None;
    for (name, build) in builds {
        let Err(error) = build_index(&mut session, deadline, (name, build)).await else {
            continue;
        };
        let lost: bool = connection_lost(&error);
        let error = logged(postgres, name, error);
        first = first.or(Some(error));
        if lost {
            return first;
        }
    }
    let closed = within(deadline, session.close()).await.err();
    first.or_else(|| closed.map(|error| logged(postgres, EVERY_INDEX, error)))
}
