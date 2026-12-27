use crate::store_test_types::Backend;
use dagnet_store::migrations::models::Schema;

pub(crate) struct MigrationTestCase {
    pub(crate) description: &'static str,
    pub(crate) backend: Backend,
    pub(crate) expected_version: i64,
}
pub(crate) struct ForeignKeyIndexTestCase {
    pub(crate) description: &'static str,
    pub(crate) backend: Backend,
    pub(crate) expected_uncovered: Vec<(String, std::collections::BTreeSet<String>)>,
}
pub(crate) struct CoreTestCase {
    pub(crate) description: &'static str,
    pub(crate) catalog_query: &'static str,
    pub(crate) backend: Backend,
    pub(crate) expected_version: i64,
}
pub(crate) struct MigrationFilesTestCase {
    pub(crate) description: &'static str,
    /// SQL files to write to an empty directory, by file name.
    pub(crate) files: &'static [&'static str],
    /// How many of the shipped migrations the directory is compared with.
    pub(crate) migrations: usize,
    /// Each number whose files don't name exactly the migration at that version.
    pub(crate) expected_mismatches: &'static [&'static str],
}
pub(crate) struct ShippedMigrationFilesTestCase {
    pub(crate) description: &'static str,
    /// The directory of shipped migration files, under the crate.
    pub(crate) directory: &'static str,
    /// Each number whose files don't name exactly the migration at that version.
    pub(crate) expected_mismatches: &'static [&'static str],
}
pub(crate) struct StoreUpgradeTestCase {
    pub(crate) description: &'static str,
    pub(crate) backend: Backend,
    pub(crate) list_indexes: &'static str,
    pub(crate) expected_indexes: Vec<&'static str>,
}
pub(crate) struct ConcurrentIndexTestCase {
    pub(crate) description: &'static str,
    pub(crate) backend: Backend,
    /// Statements run outside a transaction before the index arrives, such as a concurrent build that fails and leaves the index invalid.
    pub(crate) interrupted_build: &'static [&'static str],
    /// Lists the store's valid indexes on the orders table as `name`.
    pub(crate) list_valid_indexes: &'static str,
    pub(crate) expected_failed_statements: Vec<usize>,
    pub(crate) expected_valid_indexes: Vec<&'static str>,
}
pub(crate) struct HeldConcurrentIndexTestCase {
    pub(crate) description: &'static str,
    /// The schema the store is at before the held open.
    pub(crate) built_before: &'static Schema<'static>,
    /// What another session holds in an open transaction during the open; `{key}` is the build lock.
    pub(crate) held: &'static str,
    pub(crate) expected_valid_while_held: Vec<&'static str>,
    pub(crate) expected_valid_after: Vec<&'static str>,
}
pub(crate) struct MalformedConcurrentIndexTestCase {
    pub(crate) description: &'static str,
    pub(crate) backend: Backend,
    pub(crate) expected_still_pending: bool,
}
pub(crate) struct FailedConcurrentBuildTestCase {
    pub(crate) description: &'static str,
    pub(crate) schema: &'static Schema<'static>,
    /// Rows that make the build fail, written before the open, and the statement that clears them after it.
    pub(crate) blocking_rows: &'static str,
    pub(crate) clearing: &'static str,
    pub(crate) expected_valid_after_failure: Vec<&'static str>,
    pub(crate) expected_valid_after_retry: Vec<&'static str>,
}

pub(crate) struct BuildingConcurrentIndexTestCase {
    pub(crate) description: &'static str,
    /// The schema the store opens at, before and while another server builds an index on its orders table.
    pub(crate) schema: &'static Schema<'static>,
    pub(crate) expected_valid: Vec<&'static str>,
}

pub(crate) struct InvalidLeftoverTestCase {
    pub(crate) description: &'static str,
    /// The schema the store opens in, written as PostgreSQL needs it quoted.
    pub(crate) own_schema: &'static str,
    /// Statements run outside a transaction after the store opens, leaving an invalid index of a name the schema creates in its migration transaction.
    pub(crate) leftover: &'static [&'static str],
    pub(crate) expected_failed_statements: Vec<usize>,
    pub(crate) expected_valid_before: Vec<&'static str>,
    pub(crate) expected_valid_after: Vec<&'static str>,
}

pub(crate) struct OtherSchemaIndexTestCase {
    pub(crate) description: &'static str,
    /// Statements that build a schema named `elsewhere`, listed after the store's own schema on its search path.
    pub(crate) elsewhere: &'static [&'static str],
    /// Positions in `elsewhere` that fail, such as a unique build over duplicates that leaves an invalid index.
    pub(crate) expected_failed: Vec<usize>,
    pub(crate) expected_valid: Vec<&'static str>,
    /// The indexes `elsewhere` still has after the store opens, valid or not.
    pub(crate) expected_elsewhere: Vec<&'static str>,
}

pub(crate) struct ConcurrentOpenersTestCase {
    pub(crate) description: &'static str,
    /// The schema every server opens a new store at, all at once.
    pub(crate) schema: &'static Schema<'static>,
    pub(crate) openers: usize,
    pub(crate) rounds: usize,
    pub(crate) expected_valid: Vec<&'static str>,
}
