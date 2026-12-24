//! Decode stored bodies without evaluating them.

use std::collections::BTreeMap;

use dagnet_store::store::errors::ControlError;
use dagnet_store::store::main::decompress::decompress;
use dagnet_store::store::types::Row;
use serde::de::DeserializeOwned;
use serde_json::Value;

fn decode_body<T: DeserializeOwned>(value: &Value) -> Result<T, ControlError> {
    serde_json::from_slice(&decompress(value)?)
        .map_err(|error| ControlError::Invalid(error.to_string()))
}

pub(crate) fn read_bodies<T: DeserializeOwned>(
    rows: Vec<Row>,
    key: &str,
) -> Result<BTreeMap<String, T>, ControlError> {
    rows.into_iter()
        .map(|row| {
            let body: T = decode_body(&row["body"])?;
            Ok((row[key].as_str().unwrap_or_default().to_owned(), body))
        })
        .collect()
}
