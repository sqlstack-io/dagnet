//! The immutable snapshot and its encoded membership between staging and publication.

use std::collections::BTreeMap;

use dagnet_core::snapshot::models::PreparedSnapshot;
use uuid::Uuid;

use crate::snapshots::_helpers::publication::Membership;

/// Publication inputs kept together while the host inserts its generation header.
#[derive(Debug)]
pub struct StagedSnapshot<'a> {
    pub(crate) location_id: Uuid,
    pub(crate) target: &'a str,
    pub(crate) prepared: &'a PreparedSnapshot,
    pub(crate) bodies: [BTreeMap<&'a str, &'a [u8]>; 3],
    pub(crate) rows: Membership,
}

use crate::snapshots::constants::DEFAULT;
use crate::store::errors::ControlError;
use crate::store::models::Parameter;
use serde::{Deserialize, Serialize};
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
            Parameter::Id(self.location_id),
            Parameter::Text(self.target.clone()),
            Parameter::Text(name.into()),
        ])
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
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
    /// Runs already waiting on the snapshot's name stay on the generation they were queued on instead of moving to this one.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub pin_queued: bool,
}

#[derive(Debug)]
pub(crate) struct Generation<'a> {
    pub snapshot_id: Uuid,
    pub location_id: Uuid,
    pub target: &'a str,
    pub name: Option<&'a str>,
}
