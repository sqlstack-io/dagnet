//! What a store records once its single-version history has handed over to per-component versions.

use crate::migrations::models::{Component, Migration, Schema};

/// The history checksum of a store at the history's last version, whose components carry their own checksums.
pub const HISTORY_COMPLETE: &str = "components";

/// The last version before hosts began versioning their components separately.
pub const CORE_BASELINE: i64 = 34;

/// Shared control tables. Hosts with older stores supply their own pre-component history.
pub const CORE: Component<'static> = Component {
    name: "core",
    schema: concat!(
        include_str!("installation.sql"),
        include_str!("core.sql"),
        "\n",
        include_str!("sql/0040_calendar_renewals.sqlite.sql"),
        include_str!("sql/0041_worker_inventory.sqlite.sql"),
        include_str!("sql/0042_node_resources.sqlite.sql"),
        include_str!("sql/0043_remote_workers.sqlite.sql")
    ),
    indexes: include_str!("core_indexes.sql"),
    concurrent_indexes: include_str!("core_concurrent_indexes.sql"),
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
        Migration {
            name: "cli_session_idle",
            sqlite: include_str!("sql/0037_cli_session_idle.sqlite.sql"),
            postgres: include_str!("sql/0037_cli_session_idle.postgres.sql"),
            step: None,
            rebuilds_views: false,
        },
        Migration {
            name: "publisher_scope",
            sqlite: include_str!("sql/0038_publisher_scope.sqlite.sql"),
            postgres: include_str!("sql/0038_publisher_scope.postgres.sql"),
            step: None,
            rebuilds_views: false,
        },
        Migration {
            name: "location_work_expiry",
            sqlite: include_str!("sql/0039_location_work_expiry.sqlite.sql"),
            postgres: include_str!("sql/0039_location_work_expiry.postgres.sql"),
            step: None,
            rebuilds_views: false,
        },
        Migration {
            name: "calendar_renewals",
            sqlite: include_str!("sql/0040_calendar_renewals.sqlite.sql"),
            postgres: include_str!("sql/0040_calendar_renewals.postgres.sql"),
            step: None,
            rebuilds_views: false,
        },
        Migration {
            name: "worker_inventory",
            sqlite: include_str!("sql/0041_worker_inventory.sqlite.sql"),
            postgres: include_str!("sql/0041_worker_inventory.postgres.sql"),
            step: None,
            rebuilds_views: false,
        },
        Migration {
            name: "node_resources",
            sqlite: include_str!("sql/0042_node_resources.sqlite.sql"),
            postgres: include_str!("sql/0042_node_resources.postgres.sql"),
            step: None,
            rebuilds_views: false,
        },
        Migration {
            name: "remote_workers",
            sqlite: include_str!("sql/0043_remote_workers.sqlite.sql"),
            postgres: include_str!("sql/0043_remote_workers.postgres.sql"),
            step: None,
            rebuilds_views: false,
        },
    ],
    leading_statements: |_| Vec::new(),
};

/// Hosts that already own development locations register just the requests and approvals.
pub const PUBLICATIONS: Component<'static> = Component {
    name: "publications",
    schema: concat!(
        include_str!("publications.sql"),
        "\n",
        include_str!("publication_approvals.sql"),
        include_str!("publication_publisher.sql")
    ),
    indexes: "",
    concurrent_indexes: "",
    migrations: &[
        Migration {
            name: "publications",
            sqlite: include_str!("publications.sql"),
            postgres: include_str!("publications.sql"),
            step: None,
            rebuilds_views: false,
        },
        Migration {
            name: "publication_approvals",
            sqlite: include_str!("publication_approvals.sql"),
            postgres: include_str!("publication_approvals.sql"),
            step: None,
            rebuilds_views: false,
        },
        Migration {
            name: "publication_publisher",
            sqlite: include_str!("publication_publisher.sql"),
            postgres: include_str!("publication_publisher.sql"),
            step: None,
            rebuilds_views: false,
        },
    ],
    leading_statements: |_| Vec::new(),
};

/// The standalone migration owns the development table and keeps its original checksum.
const STANDALONE_REQUESTS: &str = concat!(
    include_str!("publications.sql"),
    include_str!("development_locations.sql")
);
const STANDALONE_PUBLICATIONS: Component<'static> = Component {
    schema: concat!(
        include_str!("publications.sql"),
        include_str!("development_locations.sql"),
        "\n",
        include_str!("publication_approvals.sql"),
        include_str!("publication_publisher.sql")
    ),
    migrations: &[
        Migration {
            sqlite: STANDALONE_REQUESTS,
            postgres: STANDALONE_REQUESTS,
            ..PUBLICATIONS.migrations[0]
        },
        PUBLICATIONS.migrations[1],
        PUBLICATIONS.migrations[2],
    ],
    ..PUBLICATIONS
};

/// The standalone scheduler appends to DagNet's lifecycle log in the same writer transaction as its run projections.
const EVENTS: Component<'static> = Component {
    name: "events",
    schema: "",
    indexes: "",
    concurrent_indexes: include_str!("event_retention_indexes.sql"),
    migrations: &[
        Migration {
            name: "events",
            sqlite: "",
            postgres: "",
            step: Some(crate::migrations::_helpers::events::install),
            rebuilds_views: false,
        },
        Migration {
            name: "event_retention_indexes",
            sqlite: "",
            postgres: "",
            step: None,
            rebuilds_views: false,
        },
    ],
    leading_statements: crate::migrations::_helpers::events::statements,
};

/// Asset results belong to DagNet, not to hosts using only the shared scheduler.
const RESULTS: Component<'static> = Component {
    name: "results",
    schema: include_str!("results.sql"),
    indexes: "",
    concurrent_indexes: "",
    migrations: &[Migration {
        name: "results",
        sqlite: include_str!("results.sql"),
        postgres: include_str!("results.sql"),
        step: None,
        rebuilds_views: false,
    }],
    leading_statements: |_| Vec::new(),
};

/// Only managed runs have worker claims. Local artifact indexes keep the original result schema.
const MANAGED_RESULTS: Component<'static> = Component {
    schema: concat!(
        include_str!("results.sql"),
        "\n",
        include_str!("node_attempts.sql")
    ),
    migrations: &[
        RESULTS.migrations[0],
        Migration {
            name: "node_attempts",
            sqlite: include_str!("node_attempts.sql"),
            postgres: include_str!("node_attempts.sql"),
            step: None,
            rebuilds_views: false,
        },
    ],
    ..RESULTS
};

/// DagNet has no stores predating component versioning.
pub const DAGNET_SCHEMA: Schema<'static> = Schema {
    prefix: "dgn_",
    baseline_version: CORE_BASELINE,
    sqlite_baseline_checksums: &[],
    postgres_baseline_checksums: &[],
    migrations: &[],
    components: &[CORE, STANDALONE_PUBLICATIONS, EVENTS, MANAGED_RESULTS],
    recreate_views: |transaction| Box::pin(async move { Ok(transaction) }),
    postgres_open_statements: &[],
};

/// A local artifact index needs result history without server accounts or run queues.
pub const LOCAL_RESULTS_SCHEMA: Schema<'static> = Schema {
    components: &[Component {
        schema: concat!(
            include_str!("installation.sql"),
            include_str!("results.sql")
        ),
        ..RESULTS
    }],
    ..DAGNET_SCHEMA
};

/// The indexes in a PostgreSQL store's own schema, where its unqualified tables and their indexes live, by name and whether each is valid, from the catalog alone, so reading them locks no table.
pub(crate) const POSTGRES_STORE_INDEXES: &str = "SELECT c.relname AS name, i.indisvalid AS valid \
     FROM pg_catalog.pg_class c JOIN pg_catalog.pg_index i ON i.indexrelid = c.oid \
     JOIN pg_catalog.pg_namespace n ON n.oid = c.relnamespace \
     WHERE n.nspname = pg_catalog.current_schema()";
