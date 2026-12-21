//! Install the standalone host's publication tables.

use crate::publication::constants::SCHEMA;
use dagnet_store::store::errors::ControlError;
use dagnet_store::store::main::{query::query, write::write};
use dagnet_store::store::models::ControlStore;

pub async fn install_publications(store: &ControlStore) -> Result<(), ControlError> {
    write(store, |mut tx| async move {
        for statement in SCHEMA {
            (tx, _) = query(tx, statement, vec![]).await?;
        }
        Ok((tx, ()))
    })
    .await
}
