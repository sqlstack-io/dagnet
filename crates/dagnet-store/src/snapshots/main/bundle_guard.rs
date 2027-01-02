//! Protect the gap between checking an object and publishing its reference without holding the writer across object I/O.
use crate::snapshots::_helpers::bundle::file_guard;
use crate::store::errors::ControlError;
use crate::store::models::ControlStore;

/// Publishers share the guard. Only retirement requires exclusive access. Closing the handle releases it on cancellation too.
pub async fn bundle_guard(
    store: &ControlStore,
    digest: &str,
    exclusive: bool,
) -> Result<Option<impl Send + use<>>, ControlError> {
    let stripe = u32::from_str_radix(digest.get(..8).unwrap_or_default(), 16)
        .map_err(|_| ControlError::Invalid("Invalid bundle digest".into()))?;
    match store {
        ControlStore::Sqlite(db) => {
            Ok(file_guard(db, stripe, exclusive)?.map(|file| (Some(file), None)))
        }
        ControlStore::Postgres(db) => {
            let mut connection = db.pool.acquire().await?.detach();
            let statement = if exclusive {
                "SELECT pg_try_advisory_lock(1145523778, $1)"
            } else {
                "SELECT pg_try_advisory_lock_shared(1145523778, $1)"
            };
            let acquired: bool = sqlx_core::query_scalar::query_scalar(statement)
                .bind(stripe.cast_signed())
                .fetch_one(&mut connection)
                .await?;
            Ok(acquired.then_some((None, Some(connection))))
        }
    }
}
