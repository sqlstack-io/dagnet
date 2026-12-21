//! Keep the wire representation independent of the store's JSON dialect.

use dagnet_store::store::errors::ControlError;
use dagnet_store::store::models::Parameter;
use serde::{Serialize, de::DeserializeOwned};
use serde_json::Value;

pub(in crate::resources) fn encode(value: &impl Serialize) -> Result<Parameter, ControlError> {
    serde_json::to_string(value)
        .map(Parameter::Text)
        .map_err(|e| ControlError::Invalid(e.to_string()))
}

pub(in crate::resources) fn decode<T: DeserializeOwned>(value: &Value) -> Result<T, ControlError> {
    let text = value
        .as_str()
        .ok_or_else(|| ControlError::Invalid("expected a resource record".into()))?;
    serde_json::from_str(text).map_err(|e| ControlError::Invalid(e.to_string()))
}
