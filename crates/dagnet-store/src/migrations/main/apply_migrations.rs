//! An explicit migration that fails when a concurrent index could not be built.

use crate::migrations::_helpers::run::migrate_with;
use crate::migrations::models::Schema;
use crate::store::errors::ControlError;
use crate::store::models::ControlStore;

/// Migrate `schema` as `migrate` does, but fail with the first concurrent index build that failed, after the migration itself has committed.
pub async fn apply_migrations(
    store: &ControlStore,
    schema: &Schema<'_>,
) -> Result<(), ControlError> {
    migrate_with(store, schema).await?.map_or(Ok(()), Err)
}
