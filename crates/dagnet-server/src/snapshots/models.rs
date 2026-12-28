//! Publications as people browse them.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

/// A checkout version within its name, or a folder snapshot's generation.
#[derive(Debug, Serialize, Deserialize, utoipa::ToSchema)]
pub struct PublicationSummary {
    pub snapshot_id: Uuid,
    pub generation: i64,
    pub snapshot_name: Option<String>,
    pub upload_bytes: Option<i64>,
    pub serving: bool,
    pub git_revision: Option<String>,
    pub git_dirty: bool,
    pub git_author: Option<String>,
    pub version: String,
    pub published_at: DateTime<Utc>,
}

/// One publication as people browse it: its commit, environment and changed definitions.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, utoipa::ToSchema)]
pub struct PublishedSnapshot<C> {
    pub snapshot_id: Uuid,
    pub generation: i64,
    pub git_revision: Option<String>,
    pub git_dirty: bool,
    pub git_author: Option<String>,
    /// Digest of the lock file and the Python and host versions; a change means dependencies changed.
    pub environment_hash: String,
    /// The version of the host that published it.
    pub version: String,
    pub published_at: DateTime<Utc>,
    /// Added, changed and removed nodes and roles, in publication order.
    pub changes: Vec<PublishedChange>,
    /// The target's connection settings as the host shows them; null when the location published none.
    pub connection: Option<C>,
}

/// A changed subject, such as `asset:orders`, or `role:analyst` (`role:` for those who can't assign roles).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
pub struct PublishedChange {
    pub change_kind: String,
    pub subject_key: String,
    /// A changed node whose source text is the same and whose compiled SQL differs, as through a macro or variable.
    #[serde(default)]
    pub compiled_only: bool,
    /// What changed in a changed node's own source or config, such as `Python and config changed`; absent when neither did.
    #[serde(default)]
    pub detail: Option<String>,
    /// A changed node's columns added, removed or retyped since the previous publication, as its definition lists them.
    #[serde(default)]
    pub columns: Vec<ColumnChange>,
}

/// One column of a changed node: `added`, `removed` or `changed`, with its type or its type change as `detail`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
pub struct ColumnChange {
    pub name: String,
    pub change_kind: String,
    pub detail: String,
}
