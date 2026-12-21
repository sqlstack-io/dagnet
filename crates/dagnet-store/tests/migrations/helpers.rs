//! Test support for a host's own schema tests: the versions, checksums and plan a schema gives, and a migration's statements.

use crate::migrations::models::{Component, Migration, MigrationPlan, Schema};
use crate::store::errors::ControlError;
use crate::store::models::ControlStore;

/// The history version a store reaches before its components.
pub fn current_version(schema: &Schema<'_>) -> i64 {
    crate::migrations::_helpers::plan::current_version(schema)
}

/// The checksum a store records for `component`, for PostgreSQL when `postgres`.
pub fn component_digest(component: &Component<'_>, postgres: bool) -> String {
    crate::migrations::_helpers::plan::component_digest(component, postgres)
}

/// The version `component` of `schema` has once its migrations have run.
pub fn component_version(schema: &Schema<'_>, component: &Component<'_>) -> i64 {
    crate::migrations::_helpers::plan::component_version(schema, component)
}

/// What opening `store`, whose recorded `(checksum, version)` is `recorded`, does with `schema`.
pub fn migration_plan(
    store: &ControlStore,
    recorded: Option<(&str, Option<i64>)>,
    schema: &Schema<'_>,
) -> Result<MigrationPlan, ControlError> {
    crate::migrations::_helpers::plan::migration_plan(store, recorded, schema)
}

/// The statements of `migration` for `store`'s database type, rendered for `schema`.
pub fn migration_sql(store: &ControlStore, schema: &Schema<'_>, migration: &Migration) -> String {
    crate::migrations::_helpers::schema_text::migration_sql(store, schema, migration)
}

/// The non-empty statements of `sql`, trimmed.
pub fn statements(sql: &str) -> Vec<&str> {
    crate::migrations::_helpers::schema_text::statements(sql).collect()
}
/// Each migration number in `directory` whose SQLite and PostgreSQL files don't name exactly the migration `migrations` holds at that version, and each migration with no files, as `NNNN: <files> / <migration>`.
pub fn migration_file_mismatches(
    directory: &std::path::Path,
    baseline: i64,
    migrations: &[Migration],
) -> Vec<String> {
    let mut files: std::collections::BTreeMap<i64, std::collections::BTreeSet<String>> =
        std::collections::BTreeMap::new();
    for entry in std::fs::read_dir(directory).expect("migration directory") {
        let name = entry.expect("migration file").file_name();
        let name = name.to_string_lossy();
        let (number, rest) = name.split_once('_').expect("numbered migration file");
        let migration = rest
            .strip_suffix(".sqlite.sql")
            .or_else(|| rest.strip_suffix(".postgres.sql"))
            .expect("SQLite or PostgreSQL migration file");
        files
            .entry(number.parse().expect("migration number"))
            .or_default()
            .insert(format!("{migration}.{}", &rest[migration.len() + 1..]));
    }
    let versions = (0..migrations.len()).map(|index| baseline + 1 + index as i64);
    files
        .keys()
        .copied()
        .chain(versions)
        .collect::<std::collections::BTreeSet<i64>>()
        .into_iter()
        .filter_map(|number| {
            let migration = usize::try_from(number - baseline - 1)
                .ok()
                .and_then(|index| migrations.get(index))
                .map(|migration| migration.name);
            let found = files.remove(&number).unwrap_or_default();
            let expected: std::collections::BTreeSet<String> = migration
                .into_iter()
                .flat_map(|name| [format!("{name}.postgres.sql"), format!("{name}.sqlite.sql")])
                .collect();
            (found != expected).then(|| {
                let found: Vec<String> = found.into_iter().collect();
                format!(
                    "{number:04}: {} / {}",
                    found.join(" "),
                    migration.unwrap_or("none")
                )
            })
        })
        .collect()
}
