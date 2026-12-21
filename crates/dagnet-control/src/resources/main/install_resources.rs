//! Install the resource queue on the host's control database.

use crate::resources::constants::SCHEMA;
use dagnet_store::store::errors::ControlError;
use dagnet_store::store::main::{query::query, write::write};
use dagnet_store::store::models::ControlStore;

pub async fn install_resources(store: &ControlStore) -> Result<(), ControlError> {
    write(store, |mut tx| async move {
        for sql in SCHEMA {
            (tx, _) = query(tx, sql, vec![]).await?;
        }
        Ok((tx, ()))
    })
    .await
}
