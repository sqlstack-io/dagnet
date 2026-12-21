//! A project name is scoped to one trusted location and target.

use crate::publication::constants::DEFAULT;
use dagnet_store::store::errors::ControlError;
use dagnet_store::store::models::Parameter;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Target {
    pub location_id: Uuid,
    pub target: String,
    #[serde(default)]
    pub allow_named_snapshots: bool,
}

impl Target {
    pub fn key(&self, name: &str) -> Result<Vec<Parameter>, ControlError> {
        if name != DEFAULT && !self.allow_named_snapshots {
            return Err(ControlError::Invalid(format!(
                "Named snapshots require allow_named_snapshots on target {}",
                self.target
            )));
        }
        if name.is_empty()
            || name.starts_with('_')
            || name.ends_with('_')
            || name.contains("__")
            || !name
                .bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_')
        {
            return Err(ControlError::Invalid(
                "Expected a snake_case snapshot name".into(),
            ));
        }
        Ok(vec![
            Parameter::Text(self.location_id.to_string()),
            Parameter::Text(self.target.clone()),
            Parameter::Text(name.into()),
        ])
    }
}

#[derive(Debug, Serialize, Deserialize)]
pub struct Source {
    pub code_hash: String,
    pub env_hash: String,
    pub size: i64,
    #[serde(default)]
    pub uri: String,
    #[serde(default)]
    pub etag: String,
    pub branch: Option<String>,
    pub commit: Option<String>,
    pub dirty: bool,
}
