//! Finds a development location without creating one, for a reader that knows the project only by a path test.

use uuid::Uuid;

use dagnet_store::store::errors::ControlError;
use dagnet_store::store::main::begin::begin;
use dagnet_store::store::main::commit::commit;
use dagnet_store::store::main::query::query;
use dagnet_store::store::models::{ControlStore, Parameter, TransactionMode};

/// The development location of `target` whose project path `same_project` accepts, such as a path that resolves to the
/// same folder; none when no project of `target` has one yet.
pub async fn find_development_location(
    store: &ControlStore,
    target: &str,
    same_project: impl Fn(&str) -> bool,
) -> Result<Option<Uuid>, ControlError> {
    let (transaction, rows) = query(
        begin(store, TransactionMode::Read).await?,
        "SELECT project_path, location_id FROM {prefix}development_locations WHERE target=$1",
        vec![Parameter::Text(target.into())],
    )
    .await?;
    commit(transaction).await?;
    rows.iter()
        .find(|row| row["project_path"].as_str().is_some_and(&same_project))
        .map(|row| {
            row["location_id"]
                .as_str()
                .unwrap_or_default()
                .parse()
                .map_err(|_| ControlError::Schema("invalid development location identity".into()))
        })
        .transpose()
}
