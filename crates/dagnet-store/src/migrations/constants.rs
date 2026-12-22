//! What a store records once its single-version history has handed over to per-component versions.

use crate::migrations::models::{Component, Migration, Schema};

/// The history checksum of a store at the history's last version, whose components carry their own checksums.
pub const HISTORY_COMPLETE: &str = "components";

/// The last version before hosts began versioning their components separately.
pub const CORE_BASELINE: i64 = 34;

/// Shared control tables. Hosts with older stores supply their own pre-component history.
pub const CORE: Component<'static> = Component {
    name: "core",
    schema: include_str!("core.sql"),
    indexes: include_str!("core_indexes.sql"),
    migrations: &[
        Migration {
            name: "rewrite_history_in_request",
            sqlite: include_str!("sql/0035_rewrite_history_in_request.sqlite.sql"),
            postgres: include_str!("sql/0035_rewrite_history_in_request.postgres.sql"),
            step: None,
            rebuilds_views: false,
        },
        Migration {
            name: "registered_kinds",
            sqlite: include_str!("sql/0036_registered_kinds.sqlite.sql"),
            postgres: include_str!("sql/0036_registered_kinds.postgres.sql"),
            step: None,
            rebuilds_views: false,
        },
    ],
    leading_statements: |_| Vec::new(),
};

/// Only the standalone host accepts checkout uploads. SQLBuild uses the core component alone here.
const PUBLICATIONS: Component<'static> = Component {
    name: "publications",
    schema: include_str!("publications.sql"),
    indexes: "",
    migrations: &[Migration {
        name: "publications",
        sqlite: include_str!("publications.sql"),
        postgres: include_str!("publications.sql"),
        step: None,
        rebuilds_views: false,
    }],
    leading_statements: |_| Vec::new(),
};

/// DagNet has no stores predating component versioning or host-specific views.
pub const DAGNET_SCHEMA: Schema<'static> = Schema {
    prefix: "dgn_",
    baseline_version: CORE_BASELINE,
    sqlite_baseline_checksums: &[],
    postgres_baseline_checksums: &[],
    migrations: &[],
    components: &[CORE, PUBLICATIONS],
    recreate_views: |transaction| Box::pin(async move { Ok(transaction) }),
    postgres_open_statements: &[],
};
